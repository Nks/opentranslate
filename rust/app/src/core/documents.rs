use std::sync::Arc;
use std::sync::MutexGuard;
use std::sync::PoisonError;

use crate::core::Core;
use crate::core::blocking::run_on_blocking;
use crate::core::document_payload::{assert_translate_payload, is_valid_file_path};
use crate::core::document_service::{
    internal_app_error, provider_document_input, resolve_formats, same_adapter, status_message,
};
use crate::document_layer::output_name::build_output_filename;
use crate::document_layer::output_write::write_document_atomically;
use crate::document_layer::screening::{inspect_source_document, load_source_document};
use crate::error::CoreError;
use crate::providers::TranslationProvider;
use crate::types::documents::{
    DocumentPickResponse, DocumentStatus, DocumentTranslateRequest, DocumentTranslateResponse,
};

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
    pub async fn document_status(&self) -> Result<DocumentStatus, CoreError> {
        let Some(adapter) = self.current_adapter() else {
            return Ok(status_message(false, Vec::new(), NO_PROVIDER_MESSAGE));
        };
        let formats = adapter.get_supported_document_formats().await?;
        if formats.is_empty() {
            return Ok(status_message(false, Vec::new(), UNSUPPORTED_MESSAGE));
        }
        Ok(status_message(true, formats, AVAILABLE_MESSAGE))
    }

    pub async fn document_select(
        &self,
        file_path: String,
    ) -> Result<DocumentPickResponse, CoreError> {
        let adapter = self.current_adapter();
        let Some(active) = adapter.as_ref() else {
            return Err(internal_app_error(NO_ACTIVE_ADAPTER_MESSAGE));
        };
        let formats = resolve_formats(active).await?;
        let screening_path = file_path.clone();
        let screened = run_on_blocking(move || inspect_source_document(&screening_path, &formats))
            .await
            .map_err(|_| internal_app_error(UNEXPECTED_FAILURE_MESSAGE))?;
        let document = screened?;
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

    pub async fn document_drop(
        &self,
        file_path: String,
    ) -> Result<DocumentPickResponse, CoreError> {
        if !is_valid_file_path(&file_path) {
            return Err(internal_app_error(INVALID_DROP_PAYLOAD));
        }
        self.document_select(file_path).await
    }

    pub async fn document_translate(
        &self,
        request: &DocumentTranslateRequest,
    ) -> Result<DocumentTranslateResponse, CoreError> {
        assert_translate_payload(request)?;
        self.assert_selected(&request.file_path)?;
        self.run_translate(request).await
    }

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
        let load_path = request.file_path.clone();
        let loaded = run_on_blocking(move || load_source_document(&load_path, &formats))
            .await
            .map_err(|_| internal_app_error(UNEXPECTED_FAILURE_MESSAGE))??;
        let source_path = loaded.document.path;
        let file_name = loaded.document.file_name;
        let translated = adapter
            .translate_document(provider_document_input(request, file_name, loaded.content))
            .await?;
        let output_path = build_output_filename(&source_path, &request.target_language);
        let write_path = output_path.clone();
        let write_content = translated.content;
        let ids = Arc::clone(&self.ids);
        run_on_blocking(move || {
            write_document_atomically(&write_path, &write_content, ids.as_ref())
        })
        .await
        .map_err(|_| internal_app_error(UNEXPECTED_FAILURE_MESSAGE))??;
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

#[cfg(test)]
mod tests {
    use super::UNEXPECTED_FAILURE_MESSAGE;
    use crate::core::blocking::run_on_blocking;
    use crate::core::document_service::internal_app_error;
    use crate::error::{CoreError, ErrorCategory};

    #[tokio::test]
    async fn a_panicking_screening_task_answers_the_unexpected_document_text() {
        let joined: Result<i32, CoreError> =
            run_on_blocking(|| -> i32 { panic!("the screening task panicked") }).await;
        let Err(mapped) = joined.map_err(|_| internal_app_error(UNEXPECTED_FAILURE_MESSAGE)) else {
            panic!("a panicking blocking task must not join as Ok");
        };
        assert_eq!(mapped.category(), ErrorCategory::InternalAppError);
        assert_eq!(mapped.message(), UNEXPECTED_FAILURE_MESSAGE);
    }
}
