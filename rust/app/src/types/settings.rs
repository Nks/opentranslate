#![allow(clippy::module_name_repetitions)]

use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::types::translation::SourceLanguageSelection;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct SettingsFile {
    pub schema_version: u64,
    pub app: AppSettings,
    pub providers: ProvidersFile,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    pub launch_at_startup: bool,
    pub theme: Theme,
    pub default_target_language: Option<String>,
    pub debounce_ms: u32,
    pub history_enabled: bool,
    pub history_retention_mode: HistoryRetentionMode,
    pub show_tray: bool,
    pub close_behavior: CloseBehavior,
    pub shortcuts: ShortcutsSettings,
    pub advanced: AdvancedSettings,
    pub active_provider: ActiveProviderSelection,
    pub target_history: Vec<String>,
    #[serde(skip)]
    pub unknown: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct ShortcutsSettings {
    pub quick_translate: String,
    pub open_main: String,
    pub quick_translate_enabled: bool,
    #[serde(skip)]
    pub unknown: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct AdvancedSettings {
    pub request_timeout_ms: u32,
    #[serde(skip)]
    pub unknown: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct ActiveProviderSelection {
    pub provider_id: Option<String>,
    pub source_selection: SourceLanguageSelection,
    pub target_language: Option<String>,
    #[serde(skip)]
    pub unknown: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ProvidersFile {
    pub google: GoogleSettings,
    pub libretranslate: LibreSettings,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase", default)]
pub struct GoogleSettings {
    pub enabled: bool,
    pub auth_mode: GoogleAuthMode,
    pub project_id: String,
    pub credentials_json_path: String,
    pub api_key: Option<String>,
    pub edition: GoogleEdition,
    pub location: Option<String>,
    pub request_timeout_ms: u32,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase", default)]
pub struct LibreSettings {
    pub enabled: bool,
    pub endpoint: String,
    pub api_key: Option<String>,
    pub request_timeout_ms: u32,
    pub allow_self_signed_tls: bool,
}

impl fmt::Debug for GoogleSettings {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("GoogleSettings")
            .field("enabled", &self.enabled)
            .field("auth_mode", &self.auth_mode)
            .field("project_id", &self.project_id)
            .field("credentials_json_path", &self.credentials_json_path)
            .field("api_key", &self.api_key.as_ref().map(|_| "[redacted]"))
            .field("edition", &self.edition)
            .field("location", &self.location)
            .field("request_timeout_ms", &self.request_timeout_ms)
            .finish()
    }
}

impl fmt::Debug for LibreSettings {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("LibreSettings")
            .field("enabled", &self.enabled)
            .field("endpoint", &self.endpoint)
            .field("api_key", &self.api_key.as_ref().map(|_| "[redacted]"))
            .field("request_timeout_ms", &self.request_timeout_ms)
            .field("allow_self_signed_tls", &self.allow_self_signed_tls)
            .finish()
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct SettingsSnapshot {
    pub app: AppSettings,
    pub providers: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct SettingsPatch {
    #[serde(
        default,
        deserialize_with = "crate::types::deserialize_present_value",
        skip_serializing_if = "Option::is_none"
    )]
    pub app: Option<Value>,
    #[serde(
        default,
        deserialize_with = "crate::types::deserialize_present_value",
        skip_serializing_if = "Option::is_none"
    )]
    pub providers: Option<Value>,
}

#[cfg_attr(feature = "ffi", derive(uniffi::Enum))]
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    #[serde(rename = "system")]
    System,
    #[serde(rename = "light")]
    Light,
    #[serde(rename = "dark")]
    Dark,
}

#[cfg_attr(feature = "ffi", derive(uniffi::Enum))]
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum HistoryRetentionMode {
    #[serde(rename = "forever")]
    Forever,
    #[serde(rename = "last-30-days")]
    Last30Days,
    #[serde(rename = "last-100-entries")]
    Last100Entries,
}

#[cfg_attr(feature = "ffi", derive(uniffi::Enum))]
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseBehavior {
    #[serde(rename = "ask")]
    Ask,
    #[serde(rename = "hide")]
    Hide,
    #[serde(rename = "quit")]
    Quit,
}

#[cfg_attr(feature = "ffi", derive(uniffi::Enum))]
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum CredentialProfile {
    #[serde(rename = "google-service-account")]
    GoogleServiceAccount,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum GoogleAuthMode {
    #[serde(rename = "service-account")]
    ServiceAccount,
    #[serde(rename = "api-key")]
    ApiKey,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum GoogleEdition {
    #[serde(rename = "basic")]
    Basic,
    #[serde(rename = "advanced")]
    Advanced,
}

#[cfg_attr(feature = "ffi", derive(uniffi::Record))]
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PickFileResponse {
    pub file_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub validation: Option<PickFileValidation>,
}

#[cfg_attr(feature = "ffi", derive(uniffi::Record))]
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PickFileValidation {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}
