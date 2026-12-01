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
mod tests {
    use super::{
        LanguageListRequest, ProviderDescriptorDto, ProviderFieldGroup, ProviderFieldType,
        ProviderSwitchRequest, ProviderSwitchResponse,
    };
    use crate::types::test_support::assert_round_trips;
    use crate::types::translation::SourceLanguageSelection;

    const IPC_TRANSLATION_638_681_GOOGLE_DESCRIPTOR: &str = r#"{
      "id": "google",
      "displayName": "Google Cloud Translation",
      "description": "Official Google Cloud Translation API. Supports Basic (v2) and Advanced (v3) editions; Advanced is required for document translation. Authentication is either a service-account JSON key or a v2 API key.",
      "settingsFields": [
        { "key": "enabled", "label": "Enable Google Cloud Translation", "type": "boolean", "required": false, "group": "general" },
        { "key": "authMode", "label": "Authentication", "description": "How to authenticate with the Cloud Translation API. Service-account unlocks Basic + Advanced; API key is v2 Basic only.", "type": "enum", "enumOptions": [ { "value": "service-account", "label": "Service account JSON" }, { "value": "api-key", "label": "API key (Basic / v2 only)" } ], "required": true, "group": "general" },
        { "key": "projectId", "label": "Google Cloud project ID", "description": "The GCP project that owns the Translation API usage.", "type": "string", "required": true, "group": "general", "placeholder": "my-gcp-project" },
        { "key": "credentialsJsonPath", "label": "Service account credentials (JSON file)", "description": "Path to a service account JSON key file on this machine. The file is read only in the main process and never sent to the renderer.", "type": "file-path", "required": true, "group": "general", "dependsOn": { "key": "authMode", "equals": "service-account" }, "validate": "google-service-account" },
        { "key": "edition", "label": "API edition", "type": "enum", "enumOptions": [ { "value": "basic", "label": "Basic (v2)" }, { "value": "advanced", "label": "Advanced (v3) \u2014 required for documents" } ], "required": true, "group": "general", "dependsOn": { "key": "authMode", "equals": "service-account" } },
        { "key": "location", "label": "Location (Advanced only)", "description": "The GCP location for Advanced API calls, e.g. \"us-central1\".", "type": "string", "required": false, "group": "general", "dependsOn": { "key": "edition", "equals": "advanced" } },
        { "key": "requestTimeoutMs", "label": "Request timeout (milliseconds)", "type": "number", "required": true, "group": "advanced" }
      ],
      "secretFields": [
        { "key": "apiKey", "label": "Google Cloud API key", "description": "Only used when Authentication is set to \"API key\". Basic/v2 only \u2014 document translation is unavailable in this mode.", "placeholder": "AIza…", "required": false }
      ]
    }"#;

    const IPC_TRANSLATION_686_707_LIBRETRANSLATE_DESCRIPTOR: &str = r#"{
      "id": "libretranslate",
      "displayName": "LibreTranslate",
      "description": "Open-source translation API. Works with the public libretranslate.com endpoint, a private deployment, or a local self-hosted instance.",
      "settingsFields": [
        { "key": "enabled", "label": "Enable LibreTranslate", "type": "boolean", "required": false, "group": "general" },
        { "key": "endpoint", "label": "Endpoint URL", "description": "The base URL of the LibreTranslate instance to use.", "type": "url", "required": true, "group": "general", "placeholder": "https://libretranslate.com" },
        { "key": "requestTimeoutMs", "label": "Request timeout (milliseconds)", "type": "number", "required": true, "group": "advanced" },
        { "key": "allowSelfSignedTls", "label": "Allow self-signed TLS certificates", "description": "Enable only for local/self-hosted deployments with a self-signed certificate. Leave off for public or private production endpoints.", "type": "boolean", "required": false, "group": "advanced" }
      ],
      "secretFields": [
        { "key": "apiKey", "label": "API key", "description": "Optional. LibreTranslate public and self-hosted deployments may run without an API key; leave empty in that case.", "placeholder": "Leave empty for anonymous access", "required": false }
      ]
    }"#;

    #[test]
    fn google_descriptor_round_trips_ipc_translation_638_681() {
        assert_round_trips::<ProviderDescriptorDto>(IPC_TRANSLATION_638_681_GOOGLE_DESCRIPTOR);
    }

    #[test]
    fn libretranslate_descriptor_round_trips_ipc_translation_686_707() {
        assert_round_trips::<ProviderDescriptorDto>(
            IPC_TRANSLATION_686_707_LIBRETRANSLATE_DESCRIPTOR,
        );
    }

    #[test]
    fn provider_switch_response_keeps_error_null_contract_182() {
        let json = r#"{
          "languages": [
            { "code": "en", "name": "English", "providerCode": "en", "supportsSource": true, "supportsTarget": true }
          ],
          "capabilities": {
            "textTranslation": true, "languageDetection": true,
            "supportedLanguagesDiscovery": true, "documentTranslation": false
          },
          "selection": { "source": { "mode": "auto" }, "target": null },
          "error": null
        }"#;
        assert_round_trips::<ProviderSwitchResponse>(json);
        let response: ProviderSwitchResponse = serde_json::from_str(json).unwrap();
        assert_eq!(response.error, None);
        assert!(
            serde_json::to_string(&response)
                .unwrap()
                .contains("\"error\":null")
        );
    }

    #[test]
    fn provider_switch_failure_carries_raw_message_ipc_translation_100() {
        assert_round_trips::<ProviderSwitchResponse>(
            r#"{
          "languages": [],
          "capabilities": { "textTranslation": false, "languageDetection": false, "supportedLanguagesDiscovery": false, "documentTranslation": false },
          "selection": { "source": { "mode": "auto" }, "target": null },
          "error": "google: /v2/languages response missing data.languages"
        }"#,
        );
    }

    #[test]
    fn selection_explicit_keeps_source_code_ipc_translation_179() {
        assert_round_trips::<super::Selection>(
            r#"{"source":{"mode":"explicit","code":"en"},"target":"es"}"#,
        );
        let auto: super::Selection =
            serde_json::from_str(r#"{"source":{"mode":"auto"},"target":null}"#).unwrap();
        assert_eq!(auto.source, SourceLanguageSelection::Auto);
        assert_eq!(auto.target, None);
    }

    #[test]
    fn provider_field_group_spellings_ipc_translation_673() {
        let cases = [
            (&ProviderFieldGroup::General, "\"general\""),
            (&ProviderFieldGroup::Advanced, "\"advanced\""),
        ];
        for (value, text) in cases {
            assert_eq!(serde_json::to_string(value).unwrap(), text);
            assert_eq!(
                &serde_json::from_str::<ProviderFieldGroup>(text).unwrap(),
                value
            );
        }
    }

    #[test]
    fn provider_field_type_spellings_ipc_translation_644_673() {
        let cases = [
            (&ProviderFieldType::String, "\"string\""),
            (&ProviderFieldType::Text, "\"text\""),
            (&ProviderFieldType::Number, "\"number\""),
            (&ProviderFieldType::Boolean, "\"boolean\""),
            (&ProviderFieldType::Enum, "\"enum\""),
            (&ProviderFieldType::Url, "\"url\""),
            (&ProviderFieldType::FilePath, "\"file-path\""),
        ];
        for (value, text) in cases {
            assert_eq!(serde_json::to_string(value).unwrap(), text);
            assert_eq!(
                &serde_json::from_str::<ProviderFieldType>(text).unwrap(),
                value
            );
        }
    }

    #[test]
    fn provider_and_language_requests_round_trip_ipc_translation_83() {
        assert_round_trips::<ProviderSwitchRequest>(r#"{"providerId":"libretranslate"}"#);
        assert_round_trips::<LanguageListRequest>(r#"{"providerId":"google"}"#);
    }

    #[test]
    fn provider_requests_accept_unvalidated_provider_ids_ipc_translation_83() {
        for loose in [
            r#"{"providerId":42}"#,
            r#"{"providerId":null}"#,
            r#"{"providerId":{"a":1}}"#,
            "{}",
        ] {
            assert_round_trips::<ProviderSwitchRequest>(loose);
            assert_round_trips::<LanguageListRequest>(loose);
        }
        let parsed: ProviderSwitchRequest =
            serde_json::from_str(r#"{"providerId":["google"]}"#).unwrap();
        assert_eq!(
            serde_json::to_value(&parsed).unwrap(),
            serde_json::json!({ "providerId": ["google"] })
        );
    }
}
