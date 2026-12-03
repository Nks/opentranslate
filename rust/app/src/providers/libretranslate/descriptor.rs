use std::sync::Arc;

use crate::error::CoreError;
use crate::providers::contract::TranslationProvider;
use crate::providers::descriptor::{AdapterDeps, ProviderDescriptor};
use crate::types::providers::{
    ProviderFieldGroup, ProviderFieldType, ProviderSecretField, ProviderSettingsField,
};

use super::PROVIDER_ID;
use super::http_client::LibreHttpClient;
use super::settings::LibreTranslateSettings;

pub(crate) fn provider_descriptor() -> ProviderDescriptor {
    ProviderDescriptor {
        id: PROVIDER_ID,
        display_name: "LibreTranslate",
        description: "Open-source translation API. Works with the public libretranslate.com \
                      endpoint, a private deployment, or a local self-hosted instance.",
        settings_fields: settings_fields(),
        secret_fields: secret_fields(),
        create_adapter,
    }
}

fn create_adapter(deps: AdapterDeps) -> Result<Arc<dyn TranslationProvider>, CoreError> {
    let settings = LibreTranslateSettings::from_settings(&deps.settings.libretranslate)?;
    Ok(LibreHttpClient::new(&settings, deps.get_secret)?.into_adapter())
}

fn settings_fields() -> Vec<ProviderSettingsField> {
    vec![
        ProviderSettingsField {
            key: "enabled".to_owned(),
            label: "Enable LibreTranslate".to_owned(),
            description: None,
            placeholder: None,
            r#type: ProviderFieldType::Boolean,
            enum_options: None,
            required: false,
            group: ProviderFieldGroup::General,
            depends_on: None,
            validate: None,
        },
        ProviderSettingsField {
            key: "endpoint".to_owned(),
            label: "Endpoint URL".to_owned(),
            description: Some("The base URL of the LibreTranslate instance to use.".to_owned()),
            placeholder: Some("https://libretranslate.com".to_owned()),
            r#type: ProviderFieldType::Url,
            enum_options: None,
            required: true,
            group: ProviderFieldGroup::General,
            depends_on: None,
            validate: None,
        },
        ProviderSettingsField {
            key: "requestTimeoutMs".to_owned(),
            label: "Request timeout (milliseconds)".to_owned(),
            description: None,
            placeholder: None,
            r#type: ProviderFieldType::Number,
            enum_options: None,
            required: true,
            group: ProviderFieldGroup::Advanced,
            depends_on: None,
            validate: None,
        },
        ProviderSettingsField {
            key: "allowSelfSignedTls".to_owned(),
            label: "Allow self-signed TLS certificates".to_owned(),
            description: Some(
                "Enable only for local/self-hosted deployments with a self-signed certificate. \
                 Leave off for public or private production endpoints."
                    .to_owned(),
            ),
            placeholder: None,
            r#type: ProviderFieldType::Boolean,
            enum_options: None,
            required: false,
            group: ProviderFieldGroup::Advanced,
            depends_on: None,
            validate: None,
        },
    ]
}

fn secret_fields() -> Vec<ProviderSecretField> {
    vec![ProviderSecretField {
        key: "apiKey".to_owned(),
        label: "API key".to_owned(),
        description: Some(
            "Optional. LibreTranslate public and self-hosted deployments may run without an \
             API key; leave empty in that case."
                .to_owned(),
        ),
        placeholder: Some("Leave empty for anonymous access".to_owned()),
        required: false,
    }]
}

#[cfg(test)]
mod tests {
    use super::provider_descriptor;
    use crate::providers::descriptor::{AdapterDeps, SecretReader};
    use crate::providers::test_support::{FixedClock, NoopSleeper};
    use crate::types::settings::{GoogleSettings, LibreSettings, ProvidersFile};
    use serde_json::Value;
    use std::sync::Arc;

    const IPC_TRANSLATION_686_707_LIBRE_DTO: &str = r#"{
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

    fn anonymous_secret() -> SecretReader {
        Arc::new(|_field: &str| Ok(None))
    }

    #[test]
    fn descriptor_dto_matches_the_inventory_verbatim_ipc_686() {
        let dto = provider_descriptor().dto();
        let expected: Value = serde_json::from_str(IPC_TRANSLATION_686_707_LIBRE_DTO).unwrap();
        assert_eq!(serde_json::to_value(dto).unwrap(), expected);
    }

    fn deps_with(endpoint: &str) -> AdapterDeps {
        AdapterDeps {
            settings: ProvidersFile {
                google: GoogleSettings::default(),
                libretranslate: LibreSettings {
                    enabled: true,
                    endpoint: endpoint.to_owned(),
                    api_key: None,
                    request_timeout_ms: 15_000,
                    allow_self_signed_tls: false,
                },
            },
            get_secret: anonymous_secret(),
            clock: Arc::new(FixedClock),
            sleeper: Arc::new(NoopSleeper),
            token_url_override: None,
            api_base_url_override: None,
        }
    }

    #[test]
    fn create_adapter_builds_from_the_validated_slice() {
        let adapter = (provider_descriptor().create_adapter)(deps_with("http://127.0.0.1:1"))
            .expect("validated slice");
        assert_eq!(adapter.id(), "libretranslate");
    }

    #[test]
    fn create_adapter_refuses_an_endpoint_outside_the_rule() {
        match (provider_descriptor().create_adapter)(deps_with("ftp://nope.example")) {
            Ok(_) => panic!("adapter built from an invalid endpoint"),
            Err(error) => assert_eq!(error.category_id(), "internal_app_error"),
        }
    }
}
