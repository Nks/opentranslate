use crate::error::CoreError;
use crate::http::BoxFuture;
use crate::types::languages::Language;
use crate::types::providers::ProviderCapabilities;
use crate::types::translation::{
    LanguageDetectionResult, SourceLanguageSelection, TranslationOutput,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct HealthStatus {
    pub(crate) ok: bool,
    pub(crate) details: Option<String>,
}

#[derive(Clone, Debug)]
pub(crate) struct ProviderTranslationInput {
    pub(crate) text: String,
    pub(crate) source: SourceLanguageSelection,
    pub(crate) target_language: String,
    pub(crate) format: Option<String>,
}

#[derive(Clone, Debug)]
pub(crate) struct DocumentTranslationInput {
    pub(crate) file_name: String,
    pub(crate) content: Vec<u8>,
    pub(crate) source: SourceLanguageSelection,
    pub(crate) target_language: String,
}

#[derive(Clone, Debug)]
pub(crate) struct DocumentTranslationOutput {
    pub(crate) content: Vec<u8>,
    pub(crate) provider: String,
}

pub(crate) trait TranslationProvider: Send + Sync {
    fn id(&self) -> &str;

    fn get_health(&self) -> BoxFuture<'_, HealthStatus>;

    fn get_supported_languages(&self) -> BoxFuture<'_, Result<Vec<Language>, CoreError>>;

    fn detect_language<'text>(
        &'text self,
        text: &'text str,
    ) -> BoxFuture<'text, Result<LanguageDetectionResult, CoreError>>;

    fn translate_text(
        &self,
        input: ProviderTranslationInput,
    ) -> BoxFuture<'_, Result<TranslationOutput, CoreError>>;

    fn supports_document_translation(&self) -> BoxFuture<'_, Result<bool, CoreError>>;

    fn get_supported_document_formats(&self) -> BoxFuture<'_, Result<Vec<String>, CoreError>>;

    fn translate_document(
        &self,
        input: DocumentTranslationInput,
    ) -> BoxFuture<'_, Result<DocumentTranslationOutput, CoreError>>;

    fn get_capabilities(&self) -> BoxFuture<'_, Result<ProviderCapabilities, CoreError>>;
}

#[cfg(test)]
mod tests {
    use super::TranslationProvider;

    fn assert_object_safe_and_shared<T: TranslationProvider + ?Sized>() {}

    #[test]
    fn contract_is_object_safe_for_the_registry() {
        assert_object_safe_and_shared::<dyn TranslationProvider>();
    }
}
