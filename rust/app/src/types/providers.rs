use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::types::languages::Language;
use crate::types::translation::SourceLanguageSelection;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ProviderSwitchRequest {
    #[serde(
        default,
        deserialize_with = "crate::types::deserialize_present_value",
        skip_serializing_if = "Option::is_none"
    )]
    pub provider_id: Option<Value>,
}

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
    pub equals: Value,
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

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct LanguageListRequest {
    #[serde(
        default,
        deserialize_with = "crate::types::deserialize_present_value",
        skip_serializing_if = "Option::is_none"
    )]
    pub provider_id: Option<Value>,
}

#[cfg(test)]
mod tests;
