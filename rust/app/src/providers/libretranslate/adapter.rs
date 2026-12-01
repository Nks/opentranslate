use crate::error::CoreError;
use crate::http::BoxFuture;
use crate::providers::contract::{
    DocumentTranslationInput, DocumentTranslationOutput, HealthStatus, ProviderTranslationInput,
    TranslationProvider,
};
use crate::types::languages::Language;
use crate::types::providers::ProviderCapabilities;
use crate::types::translation::{LanguageDetectionResult, TranslationOutput};

use super::PROVIDER_ID;
use super::http_client::LibreHttpClient;

pub(crate) struct LibreTranslateAdapter {
    client: LibreHttpClient,
}

impl LibreTranslateAdapter {
    pub(crate) const fn new(client: LibreHttpClient) -> Self {
        Self { client }
    }
}

impl TranslationProvider for LibreTranslateAdapter {
    fn id(&self) -> &str {
        PROVIDER_ID
    }

    fn get_health(&self) -> BoxFuture<'_, HealthStatus> {
        Box::pin(async move {
            match self.client.list_languages().await {
                Ok(_) => HealthStatus {
                    ok: true,
                    details: None,
                },
                Err(error) => HealthStatus {
                    ok: false,
                    details: Some(error.parts().message.clone()),
                },
            }
        })
    }

    fn get_supported_languages(&self) -> BoxFuture<'_, Result<Vec<Language>, CoreError>> {
        Box::pin(self.client.list_languages())
    }

    fn detect_language<'text>(
        &'text self,
        text: &'text str,
    ) -> BoxFuture<'text, Result<LanguageDetectionResult, CoreError>> {
        Box::pin(self.client.detect(text))
    }

    fn translate_text(
        &self,
        input: ProviderTranslationInput,
    ) -> BoxFuture<'_, Result<TranslationOutput, CoreError>> {
        Box::pin(self.client.translate(input))
    }

    fn supports_document_translation(&self) -> BoxFuture<'_, Result<bool, CoreError>> {
        Box::pin(async move { Ok(self.client.probe_document_support().await) })
    }

    fn get_supported_document_formats(&self) -> BoxFuture<'_, Result<Vec<String>, CoreError>> {
        Box::pin(self.client.fetch_document_formats())
    }

    fn translate_document(
        &self,
        input: DocumentTranslationInput,
    ) -> BoxFuture<'_, Result<DocumentTranslationOutput, CoreError>> {
        Box::pin(async move {
            Ok(DocumentTranslationOutput {
                content: self.client.translate_file(input).await?,
                provider: PROVIDER_ID.to_owned(),
            })
        })
    }

    fn get_capabilities(&self) -> BoxFuture<'_, Result<ProviderCapabilities, CoreError>> {
        Box::pin(async move {
            Ok(ProviderCapabilities {
                text_translation: true,
                language_detection: true,
                supported_languages_discovery: true,
                document_translation: self.client.probe_document_support().await,
            })
        })
    }
}
