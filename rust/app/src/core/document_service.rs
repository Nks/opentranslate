use std::sync::Arc;

use crate::error::{CoreError, ErrorCategory};
use crate::http::app_message_error;
use crate::providers::{DocumentTranslationInput, TranslationProvider};
use crate::types::documents::{DocumentSourceLanguage, DocumentStatus, DocumentTranslateRequest};
use crate::types::translation::SourceLanguageSelection;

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
    use super::unsupported_provider;
    use crate::error::ErrorCategory;

    #[test]
    fn an_unsupported_provider_names_itself_in_the_message() {
        let error = unsupported_provider("deepl");
        assert_eq!(error.category(), ErrorCategory::UnsupportedDocumentType);
        assert_eq!(
            error.message(),
            "provider \"deepl\" does not support document translation"
        );
    }
}
