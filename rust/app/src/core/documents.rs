//! The `document:status`, `document:select`, `document:drop`,
//! `document:translate` and `document:reveal` channels, ported from
//! `electron/services/documents/handlers.ts` and `electron/services/documents/
//! service.ts` on top of the crate's document file layer, per
//! `rust/research/ipc-documents.md` sections 1 to 6 and `rust/CONTRACT.md` 3.5.
//! The native open dialog and the Finder reveal are UI-side: select answers
//! with what the chosen file is, reveal answers with the last output path.
//! The allowlist selection and the last output path live as this object's
//! state; every state write happens after the last await, so a dropped
//! future leaves neither half-updated nor behind (CONTRACT section 5).

use std::sync::Arc;
use std::sync::MutexGuard;
use std::sync::PoisonError;

use crate::core::Core;
use crate::core::document_payload::{assert_translate_payload, is_valid_file_path};
use crate::document_layer::output_name::build_output_filename;
use crate::document_layer::output_write::write_document_atomically;
use crate::document_layer::screening::{inspect_source_document, load_source_document};
use crate::error::{CoreError, ErrorCategory};
use crate::http::app_message_error;
use crate::providers::{DocumentTranslationInput, TranslationProvider};
use crate::types::documents::{
    DocumentPickResponse, DocumentSourceLanguage, DocumentStatus, DocumentTranslateRequest,
    DocumentTranslateResponse,
};
use crate::types::translation::SourceLanguageSelection;

const NO_PROVIDER_MESSAGE: &str = "No provider selected";
const UNSUPPORTED_MESSAGE: &str = "Document translation not supported by this provider";
const AVAILABLE_MESSAGE: &str = "Document translation available";
const INVALID_DROP_PAYLOAD: &str = "document:drop: invalid request payload";
const NOT_SELECTED_MESSAGE: &str =
    "document:translate: file was not selected through the document picker";
const PROVIDER_CHANGED_SINCE_SELECT: &str = "document:translate: the provider changed since the file was selected \u{2014} Select the file again.";
const PROVIDER_CHANGED_DURING_CHECK: &str = "document:select: the provider changed while the file was being checked \u{2014} Select the file again.";
const NOTHING_TO_REVEAL_MESSAGE: &str = "document:reveal: no translated file to show yet";
const NO_ACTIVE_ADAPTER_MESSAGE: &str = "no active provider adapter";
const UNEXPECTED_FAILURE_MESSAGE: &str = "document: translation failed unexpectedly";

pub(crate) struct DocumentSelection {
    pub(crate) file_path: String,
    pub(crate) adapter: Arc<dyn TranslationProvider>,
}

impl Core {
    /// `document:status`: the capability answer for the active adapter. The
    /// formats list is probed on every call and never cached; a formats
    /// lookup failure rejects rather than reporting unsupported. Selects and
    /// the last output path are untouched.
    ///
    /// # Errors
    /// The adapter's own provider errors, unchanged.
    pub async fn document_status(&self) -> Result<DocumentStatus, CoreError> {
        let Some(adapter) = self.current_adapter() else {
            return Ok(status_message(false, Vec::new(), NO_PROVIDER_MESSAGE));
        };
        let formats = adapter
            .get_supported_document_formats()
            .await
            .map_err(to_document_error)?;
        if formats.is_empty() {
            return Ok(status_message(false, Vec::new(), UNSUPPORTED_MESSAGE));
        }
        Ok(status_message(true, formats, AVAILABLE_MESSAGE))
    }

    /// `document:pick` and `document:drop` share this half: the post-dialog
    /// selection. One fresh formats probe, full file screening, and only then
    /// the allowlist write; a failed select keeps the previous selection, and
    /// a provider swap while the file was being checked rejects the pick.
    ///
    /// # Errors
    /// Screening, formats and provider-change errors per CONTRACT 6.4
    /// group D.
    pub async fn document_select(
        &self,
        file_path: String,
    ) -> Result<DocumentPickResponse, CoreError> {
        let adapter = self.current_adapter();
        let Some(active) = adapter.as_ref() else {
            return Err(internal_app_error(NO_ACTIVE_ADAPTER_MESSAGE));
        };
        let formats = resolve_formats(active).await.map_err(to_document_error)?;
        let document = inspect_source_document(&file_path, &formats).map_err(to_document_error)?;
        if !same_adapter(adapter.as_ref(), self.current_adapter().as_ref()) {
            return Err(internal_app_error(PROVIDER_CHANGED_DURING_CHECK));
        }
        *self.lock_document_selection() = Some(DocumentSelection {
            file_path: file_path.clone(),
            adapter: Arc::clone(active),
        });
        Ok(DocumentPickResponse {
            file_path,
            file_name: document.file_name,
            extension: document.extension,
        })
    }

    /// `document:drop`: a file the UI resolved from the drop, guarded by the
    /// shipped drop payload rules (1 to 4096 characters, no NUL) answered
    /// with the drop-channel invalid-payload text before any probe runs.
    ///
    /// # Errors
    /// `internal_app_error` for a payload outside the schema, then the same
    /// errors as `document_select`.
    pub async fn document_drop(
        &self,
        file_path: String,
    ) -> Result<DocumentPickResponse, CoreError> {
        if !is_valid_file_path(&file_path) {
            return Err(internal_app_error(INVALID_DROP_PAYLOAD));
        }
        self.document_select(file_path).await
    }

    /// `document:translate`: payload value rules first, then the allowlist
    /// (path-string equality against the latest selection plus adapter
    /// identity), then a fresh formats probe, a re-screening re-read of the
    /// file, the upload and download, the atomic output write, and only on
    /// success the recorded last output path.
    ///
    /// # Errors
    /// Every CONTRACT 6.4 group D translate error; adapter and file errors
    /// pass through unchanged.
    pub async fn document_translate(
        &self,
        request: &DocumentTranslateRequest,
    ) -> Result<DocumentTranslateResponse, CoreError> {
        assert_translate_payload(request)?;
        self.assert_selected(&request.file_path)?;
        self.run_translate(request).await.map_err(to_document_error)
    }

    /// `document:reveal`: the last successful translate output path,
    /// surviving later failures, provider switches and new selections. The
    /// UI performs the reveal on it; nothing here touches the file system.
    ///
    /// # Errors
    /// `internal_app_error` when no translate has succeeded yet.
    pub fn document_reveal_target(&self) -> Result<String, CoreError> {
        self.lock_last_output()
            .clone()
            .ok_or_else(|| internal_app_error(NOTHING_TO_REVEAL_MESSAGE))
    }

    fn assert_selected(&self, file_path: &str) -> Result<(), CoreError> {
        let selection = self.lock_document_selection();
        let Some(selected) = selection.as_ref() else {
            return Err(internal_app_error(NOT_SELECTED_MESSAGE));
        };
        if selected.file_path != file_path {
            return Err(internal_app_error(NOT_SELECTED_MESSAGE));
        }
        if !same_adapter(Some(&selected.adapter), self.current_adapter().as_ref()) {
            return Err(internal_app_error(PROVIDER_CHANGED_SINCE_SELECT));
        }
        Ok(())
    }

    async fn run_translate(
        &self,
        request: &DocumentTranslateRequest,
    ) -> Result<DocumentTranslateResponse, CoreError> {
        let Some(adapter) = self.current_adapter() else {
            return Err(internal_app_error(NO_ACTIVE_ADAPTER_MESSAGE));
        };
        let formats = resolve_formats(&adapter).await?;
        let loaded = load_source_document(&request.file_path, &formats)?;
        let source_path = loaded.document.path;
        let file_name = loaded.document.file_name;
        let translated = adapter
            .translate_document(provider_document_input(request, file_name, loaded.content))
            .await?;
        let output_path = build_output_filename(&source_path, &request.target_language);
        write_document_atomically(&output_path, &translated.content, self.ids.as_ref())?;
        *self.lock_last_output() = Some(output_path.clone());
        Ok(DocumentTranslateResponse {
            output_path,
            provider: translated.provider,
        })
    }

    fn lock_document_selection(&self) -> MutexGuard<'_, Option<DocumentSelection>> {
        self.document_selection
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn lock_last_output(&self) -> MutexGuard<'_, Option<String>> {
        self.document_last_output
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

async fn resolve_formats(adapter: &Arc<dyn TranslationProvider>) -> Result<Vec<String>, CoreError> {
    let formats = adapter.get_supported_document_formats().await?;
    if formats.is_empty() {
        return Err(unsupported_provider(adapter.id()));
    }
    Ok(formats)
}

fn provider_document_input(
    request: &DocumentTranslateRequest,
    file_name: String,
    content: Vec<u8>,
) -> DocumentTranslationInput {
    DocumentTranslationInput {
        file_name,
        content,
        source: match &request.source_language {
            DocumentSourceLanguage::Auto(_) => SourceLanguageSelection::Auto,
            DocumentSourceLanguage::Explicit(explicit) => SourceLanguageSelection::Explicit {
                code: explicit.code.clone(),
            },
        },
        target_language: request.target_language.clone(),
    }
}

fn same_adapter(
    left: Option<&Arc<dyn TranslationProvider>>,
    right: Option<&Arc<dyn TranslationProvider>>,
) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => Arc::ptr_eq(left, right),
        (None, None) => true,
        _ => false,
    }
}

fn to_document_error(error: CoreError) -> CoreError {
    match error {
        CoreError::Unknown(_) => internal_app_error(UNEXPECTED_FAILURE_MESSAGE),
        categorized => categorized,
    }
}

fn status_message(supported: bool, formats: Vec<String>, message: &str) -> DocumentStatus {
    DocumentStatus {
        supported,
        formats,
        message: message.to_owned(),
    }
}

fn internal_app_error(message: &str) -> CoreError {
    app_message_error(ErrorCategory::InternalAppError, message)
}

fn unsupported_provider(adapter_id: &str) -> CoreError {
    app_message_error(
        ErrorCategory::UnsupportedDocumentType,
        &format!("provider \"{adapter_id}\" does not support document translation"),
    )
}

#[cfg(test)]
mod tests {
    use super::to_document_error;
    use crate::error::{CoreError, ErrorCategory, ErrorParts};

    #[test]
    fn an_uncategorized_failure_answers_the_unexpected_text_only() {
        let raw = CoreError::Unknown(ErrorParts::with_detail(
            "TypeError",
            "cannot read properties",
            "",
            "cannot read properties",
        ));
        let mapped = to_document_error(raw);
        assert_eq!(mapped.category(), ErrorCategory::InternalAppError);
        assert_eq!(
            mapped.parts().message,
            "document: translation failed unexpectedly"
        );
        assert_eq!(mapped.parts().app_text, mapped.parts().message);
        assert_eq!(mapped.parts().detail, None);
        let categorized = CoreError::RateLimited(ErrorParts::app(
            "AppError",
            "libretranslate: http 429 \u{2014} Too Many Requests",
        ));
        assert_eq!(to_document_error(categorized.clone()), categorized);
    }
}
