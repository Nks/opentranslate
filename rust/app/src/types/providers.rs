use std::fmt;

use serde::{Deserialize, Serialize};

use crate::types::languages::Language;
use crate::types::translation::SourceLanguageSelection;

#[cfg_attr(feature = "ffi", derive(uniffi::Record))]
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ProviderSwitchResponse {
    pub languages: Vec<Language>,
    pub capabilities: ProviderCapabilities,
    pub selection: Selection,
    pub error: Option<String>,
}

#[cfg_attr(feature = "ffi", derive(uniffi::Record))]
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ProviderCheckResponse {
    pub language_count: u32,
    pub capabilities: ProviderCapabilities,
    pub error: Option<String>,
}

#[cfg_attr(feature = "ffi", derive(uniffi::Record))]
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Selection {
    pub source: SourceLanguageSelection,
    pub target: Option<String>,
}

#[cfg_attr(feature = "ffi", derive(uniffi::Record))]
#[allow(clippy::struct_excessive_bools)]
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ProviderCapabilities {
    pub text_translation: bool,
    pub language_detection: bool,
    pub supported_languages_discovery: bool,
    pub document_translation: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ProviderDescriptorDto {
    pub id: String,
    pub display_name: String,
    pub description: String,
    pub settings_fields: Vec<ProviderSettingsField>,
    pub secret_fields: Vec<ProviderSecretField>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ProviderSettingsField {
    pub key: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placeholder: Option<String>,
    #[serde(rename = "type")]
    pub r#type: ProviderFieldType,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enum_options: Option<Vec<ProviderFieldEnumOption>>,
    pub required: bool,
    pub group: ProviderFieldGroup,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub depends_on: Option<ProviderFieldDependency>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub validate: Option<crate::types::settings::CredentialProfile>,
}

#[cfg_attr(feature = "ffi", derive(uniffi::Record))]
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ProviderSecretField {
    pub key: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placeholder: Option<String>,
    pub required: bool,
}

#[cfg_attr(feature = "ffi", derive(uniffi::Record))]
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ProviderFieldEnumOption {
    pub value: String,
    pub label: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ProviderFieldDependency {
    pub key: String,
    pub equals: ProviderValue,
}

#[cfg_attr(feature = "ffi", derive(uniffi::Enum))]
#[derive(Clone, PartialEq, Eq)]
pub enum ProviderValue {
    Boolean { value: bool },
    Text { text: String },
    Number { value: u32 },
    Clear,
}

impl fmt::Debug for ProviderValue {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Boolean { value } => formatter
                .debug_struct("Boolean")
                .field("value", value)
                .finish(),
            Self::Text { .. } => formatter
                .debug_struct("Text")
                .field("text", &"[redacted]")
                .finish(),
            Self::Number { value } => formatter
                .debug_struct("Number")
                .field("value", value)
                .finish(),
            Self::Clear => formatter.write_str("Clear"),
        }
    }
}

impl ProviderValue {
    #[must_use]
    pub fn text(value: &str) -> Self {
        Self::Text {
            text: value.to_owned(),
        }
    }

    #[must_use]
    pub fn as_text(&self) -> Option<&str> {
        match self {
            Self::Text { text } => Some(text),
            _ => None,
        }
    }
}

impl From<bool> for ProviderValue {
    fn from(value: bool) -> Self {
        Self::Boolean { value }
    }
}

impl From<&str> for ProviderValue {
    fn from(text: &str) -> Self {
        Self::text(text)
    }
}

impl From<String> for ProviderValue {
    fn from(text: String) -> Self {
        Self::Text { text }
    }
}

impl From<u32> for ProviderValue {
    fn from(value: u32) -> Self {
        Self::Number { value }
    }
}

#[cfg_attr(feature = "ffi", derive(uniffi::Enum))]
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProviderFieldGroup {
    #[serde(rename = "general")]
    General,
    #[serde(rename = "advanced")]
    Advanced,
}

#[cfg_attr(feature = "ffi", derive(uniffi::Enum))]
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProviderFieldType {
    #[serde(rename = "string")]
    String,
    #[serde(rename = "text")]
    Text,
    #[serde(rename = "number")]
    Number,
    #[serde(rename = "boolean")]
    Boolean,
    #[serde(rename = "enum")]
    Enum,
    #[serde(rename = "url")]
    Url,
    #[serde(rename = "file-path")]
    FilePath,
}

#[cfg(test)]
mod tests;
