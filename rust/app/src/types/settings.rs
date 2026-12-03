#![allow(clippy::module_name_repetitions)]

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::types::translation::SourceLanguageSelection;

mod patch;

pub use patch::{
    ActiveProviderPatch, AdvancedPatch, AppSettingsPatch, ClearableText, ProviderSettingsPatch,
    SettingsPatch, ShortcutsPatch,
};

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct SettingsFile {
    pub schema_version: u64,
    pub app: AppSettings,
    pub providers: ProvidersFile,
}

#[cfg_attr(feature = "ffi", derive(uniffi::Record))]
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
}

#[cfg_attr(feature = "ffi", derive(uniffi::Record))]
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct ShortcutsSettings {
    pub quick_translate: String,
    pub open_main: String,
    pub quick_translate_enabled: bool,
}

#[cfg_attr(feature = "ffi", derive(uniffi::Record))]
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct AdvancedSettings {
    pub request_timeout_ms: u32,
}

#[cfg_attr(feature = "ffi", derive(uniffi::Record))]
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct ActiveProviderSelection {
    pub provider_id: Option<String>,
    pub source_selection: SourceLanguageSelection,
    pub target_language: Option<String>,
}

#[cfg_attr(feature = "ffi", derive(uniffi::Record))]
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ProvidersFile {
    pub google: GoogleSettings,
    pub libretranslate: LibreSettings,
}

#[cfg_attr(feature = "ffi", derive(uniffi::Record))]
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

#[cfg_attr(feature = "ffi", derive(uniffi::Record))]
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

#[cfg_attr(feature = "ffi", derive(uniffi::Record))]
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct SettingsSnapshot {
    pub app: AppSettings,
    pub providers: ProvidersFile,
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

#[cfg_attr(feature = "ffi", derive(uniffi::Enum))]
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum GoogleAuthMode {
    #[serde(rename = "service-account")]
    ServiceAccount,
    #[serde(rename = "api-key")]
    ApiKey,
}

impl GoogleAuthMode {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ServiceAccount => "service-account",
            Self::ApiKey => "api-key",
        }
    }

    #[must_use]
    pub fn from_text(text: &str) -> Option<Self> {
        match text {
            "service-account" => Some(Self::ServiceAccount),
            "api-key" => Some(Self::ApiKey),
            _ => None,
        }
    }
}

#[cfg_attr(feature = "ffi", derive(uniffi::Enum))]
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum GoogleEdition {
    #[serde(rename = "basic")]
    Basic,
    #[serde(rename = "advanced")]
    Advanced,
}

impl GoogleEdition {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Basic => "basic",
            Self::Advanced => "advanced",
        }
    }

    #[must_use]
    pub fn from_text(text: &str) -> Option<Self> {
        match text {
            "basic" => Some(Self::Basic),
            "advanced" => Some(Self::Advanced),
            _ => None,
        }
    }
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

#[cfg(test)]
mod tests;
