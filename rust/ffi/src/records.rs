use opentranslate_core::types::providers::{
    ProviderFieldEnumOption, ProviderFieldGroup, ProviderFieldType, ProviderSecretField,
};
use opentranslate_core::types::secrets::REDACTED;
use opentranslate_core::types::settings::{
    CloseBehavior, CredentialProfile, HistoryRetentionMode, Theme,
};
use opentranslate_core::types::translation::SourceLanguageSelection;

#[derive(Debug, uniffi::Record)]
#[uniffi(name = "AppSettings")]
pub struct FfiAppSettings {
    pub launch_at_startup: bool,
    pub theme: Theme,
    pub default_target_language: Option<String>,
    pub debounce_ms: f64,
    pub history_enabled: bool,
    pub history_retention_mode: HistoryRetentionMode,
    pub show_tray: bool,
    pub close_behavior: CloseBehavior,
    pub shortcuts: FfiShortcutsSettings,
    pub advanced: FfiAdvancedSettings,
    pub active_provider: FfiActiveProviderSelection,
    pub target_history: Vec<String>,
    pub unknown: String,
}

#[derive(Debug, uniffi::Record)]
#[uniffi(name = "ShortcutsSettings")]
pub struct FfiShortcutsSettings {
    pub quick_translate: String,
    pub open_main: String,
    pub quick_translate_enabled: bool,
    pub unknown: String,
}

#[derive(Debug, uniffi::Record)]
#[uniffi(name = "AdvancedSettings")]
pub struct FfiAdvancedSettings {
    pub request_timeout_ms: f64,
    pub unknown: String,
}

#[derive(Debug, uniffi::Record)]
#[uniffi(name = "ActiveProviderSelection")]
pub struct FfiActiveProviderSelection {
    pub provider_id: Option<String>,
    pub source_selection: SourceLanguageSelection,
    pub target_language: Option<String>,
    pub unknown: String,
}

#[derive(Debug, uniffi::Record)]
#[uniffi(name = "SettingsSnapshot")]
pub struct FfiSettingsSnapshot {
    pub app: FfiAppSettings,
    pub providers: String,
}

#[derive(Debug, uniffi::Record)]
#[uniffi(name = "SettingsPatch")]
pub struct FfiSettingsPatch {
    pub app: Option<String>,
    pub providers: Option<String>,
}

#[derive(Debug, uniffi::Record)]
#[uniffi(name = "ProviderFieldDependency")]
pub struct FfiProviderFieldDependency {
    pub key: String,
    pub equals: String,
}

#[derive(Debug, uniffi::Record)]
#[uniffi(name = "ProviderSettingsField")]
pub struct FfiProviderSettingsField {
    pub key: String,
    pub label: String,
    pub description: Option<String>,
    pub placeholder: Option<String>,
    pub r#type: ProviderFieldType,
    pub enum_options: Option<Vec<ProviderFieldEnumOption>>,
    pub required: bool,
    pub group: ProviderFieldGroup,
    pub depends_on: Option<FfiProviderFieldDependency>,
    pub validate: Option<CredentialProfile>,
}

#[derive(Debug, uniffi::Record)]
#[uniffi(name = "ProviderDescriptorDto")]
pub struct FfiProviderDescriptorDto {
    pub id: String,
    pub display_name: String,
    pub description: String,
    pub settings_fields: Vec<FfiProviderSettingsField>,
    pub secret_fields: Vec<ProviderSecretField>,
}

#[derive(Debug, uniffi::Record)]
#[uniffi(name = "ProviderSwitchRequest")]
pub struct FfiProviderSwitchRequest {
    pub provider_id: String,
}

#[derive(Debug, uniffi::Record)]
#[uniffi(name = "LanguageListRequest")]
pub struct FfiLanguageListRequest {
    pub provider_id: String,
}

#[derive(Debug, uniffi::Record)]
#[uniffi(name = "TranslationInput")]
pub struct FfiTranslationInput {
    pub text: String,
    pub source: SourceLanguageSelection,
    pub target_language: String,
    pub format: Option<String>,
    pub timeout_ms: Option<f64>,
}

#[derive(Debug, uniffi::Record)]
#[uniffi(name = "TranslationOutput")]
pub struct FfiTranslationOutput {
    pub translated_text: String,
    pub detected_source_language: Option<String>,
    pub provider: String,
    pub raw_metadata: Option<String>,
}

#[derive(Debug, uniffi::Record)]
#[uniffi(name = "LanguageDetectionResult")]
pub struct FfiLanguageDetectionResult {
    pub detected_language: String,
    pub confidence: Option<f64>,
}

#[derive(Debug, uniffi::Record)]
#[uniffi(name = "HistoryEntry")]
pub struct FfiHistoryEntry {
    pub id: String,
    pub source_text: String,
    pub translated_text: String,
    pub source_language_code: String,
    pub target_language_code: String,
    pub provider: String,
    pub created_at: String,
}

#[derive(Debug, uniffi::Record)]
#[uniffi(name = "HistoryAddRequest")]
pub struct FfiHistoryAddRequest {
    pub source_text: String,
    pub translated_text: String,
    pub source_language_code: String,
    pub target_language_code: String,
    pub provider: String,
}

#[derive(Debug, uniffi::Record)]
#[uniffi(name = "HistoryListRequest")]
pub struct FfiHistoryListRequest {
    pub limit: Option<f64>,
    pub offset: Option<f64>,
}

#[derive(Debug, uniffi::Record)]
#[uniffi(name = "HistorySearchRequest")]
pub struct FfiHistorySearchRequest {
    pub query: String,
    pub limit: Option<f64>,
}

#[derive(Debug, uniffi::Record)]
#[uniffi(name = "HistoryDeleteRequest")]
pub struct FfiHistoryDeleteRequest {
    pub id: String,
}

#[derive(Debug, uniffi::Record)]
#[uniffi(name = "HistoryToggleRequest")]
pub struct FfiHistoryToggleRequest {
    pub enabled: bool,
}

#[derive(uniffi::Record)]
#[uniffi(name = "SecretsSetRequest")]
pub struct FfiSecretsSetRequest {
    pub provider_id: String,
    pub secret: String,
}

impl std::fmt::Debug for FfiSecretsSetRequest {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("FfiSecretsSetRequest")
            .field("provider_id", &self.provider_id)
            .field("secret", &REDACTED)
            .finish()
    }
}

#[derive(Debug, uniffi::Record)]
#[uniffi(name = "SecretsTestRequest")]
pub struct FfiSecretsTestRequest {
    pub provider_id: String,
}

#[derive(Debug, Clone, uniffi::Enum)]
#[uniffi(name = "DocumentSourceLanguage")]
pub enum FfiDocumentSourceLanguage {
    Auto,
    Explicit { code: String },
}

#[derive(Debug, Clone, uniffi::Record)]
#[uniffi(name = "DocumentTranslateRequest")]
pub struct FfiDocumentTranslateRequest {
    pub file_path: String,
    pub source_language: FfiDocumentSourceLanguage,
    pub target_language: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
#[uniffi(name = "SettingsWriteReason")]
pub enum FfiSettingsWriteReason {
    Unreadable,
    NewerVersion,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
#[uniffi(name = "SettingsWriteBlock")]
pub struct FfiSettingsWriteBlock {
    pub reason: FfiSettingsWriteReason,
    pub path: String,
    pub detail: String,
    pub app_text: String,
    pub message: String,
}
