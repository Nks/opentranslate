//! The shared plumbing behind the document channel methods on `Core`: the
//! fresh formats probe, the provider translate-input build, the
//! adapter-identity comparison, the status answer shapes and the shipped
//! error mapping of `electron/services/documents/service.ts`.

use std::sync::Arc;

use crate::error::{CoreError, ErrorCategory};
use crate::http::app_message_error;
use crate::providers::{DocumentTranslationInput, TranslationProvider};
use crate::types::documents::{DocumentSourceLanguage, DocumentStatus, DocumentTranslateRequest};
use crate::types::translation::SourceLanguageSelection;

const UNEXPECTED_FAILURE_MESSAGE: &str = "document: translation failed unexpectedly";

pub(crate) async fn resolve_formats(
    adapter: &Arc<dyn TranslationProvider>,
) -> Result<Vec<String>, CoreError> {
    let formats = adapter.get_supported_document_formats().await?;
    if formats.is_empty() {
        return Err(unsupported_provider(adapter.id()));
    }
    Ok(formats)
}

pub(crate) fn provider_document_input(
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

pub(crate) fn same_adapter(
    left: Option<&Arc<dyn TranslationProvider>>,
    right: Option<&Arc<dyn TranslationProvider>>,
) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => Arc::ptr_eq(left, right),
        (None, None) => true,
        _ => false,
    }
}

pub(crate) fn to_document_error(error: CoreError) -> CoreError {
    match error {
        CoreError::Unknown(_) => internal_app_error(UNEXPECTED_FAILURE_MESSAGE),
        categorized => categorized,
    }
}

pub(crate) fn status_message(
    supported: bool,
    formats: Vec<String>,
    message: &str,
) -> DocumentStatus {
    DocumentStatus {
        supported,
        formats,
        message: message.to_owned(),
    }
}

pub(crate) fn internal_app_error(message: &str) -> CoreError {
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
