use std::sync::Arc;

use tokio::sync::OnceCell;

use crate::error::CoreError;
use crate::providers::contract::TranslationProvider;
use crate::providers::descriptor::{AdapterDeps, ProviderDescriptor};
use crate::types::providers::{
    ProviderFieldDependency, ProviderFieldEnumOption, ProviderFieldGroup, ProviderFieldType,
    ProviderSecretField, ProviderSettingsField, ProviderValue,
};
use crate::types::settings::{
    CredentialProfile, GoogleAuthMode as FileAuthMode, GoogleEdition as FileEdition,
};

use super::PRODUCTION_BASE_URL;
use super::PROVIDER_ID;
use super::auth::{GoogleTokenClient, GoogleTokenClientConfig, PRODUCTION_TOKEN_URL};
use super::client::{GoogleAuth, GoogleHttpClient, TokenProvider};
use super::settings::{GoogleAuthMode, GoogleProviderSettings};

pub(crate) fn provider_descriptor() -> ProviderDescriptor {
    ProviderDescriptor {
        id: PROVIDER_ID,
        display_name: "Google Cloud Translation",
        description: "Official Google Cloud Translation API. Supports Basic (v2) and Advanced \
                      (v3) editions; Advanced is required for document translation. \
                      Authentication is either a service-account JSON key or a v2 API key.",
        settings_fields: settings_fields(),
        secret_fields: secret_fields(),
        create_adapter,
    }
}

fn create_adapter(deps: AdapterDeps) -> Result<Arc<dyn TranslationProvider>, CoreError> {
    let settings = GoogleProviderSettings::from_settings(&deps.settings.google);
    let base_url = deps
        .api_base_url_override
        .as_deref()
        .unwrap_or(PRODUCTION_BASE_URL);
    match settings.auth_mode {
        GoogleAuthMode::ApiKey { inline_key } => {
            let client = GoogleHttpClient::new(
                base_url,
                settings.request_timeout,
                GoogleAuth::ApiKey {
                    get_secret: deps.get_secret,
                    inline_key,
                    resolved_key: OnceCell::new(),
                },
            )?;
            Ok(client.into_adapter())
        }
        GoogleAuthMode::ServiceAccount {
            credentials_json_path,
        } => {
            let token_client = GoogleTokenClient::new(GoogleTokenClientConfig {
                credentials_json_path,
                token_url: deps
                    .token_url_override
                    .unwrap_or_else(|| PRODUCTION_TOKEN_URL.to_owned()),
                request_timeout: settings.request_timeout,
                clock: deps.clock,
                sleeper: deps.sleeper,
            })?;
            let client = GoogleHttpClient::new(
                base_url,
                settings.request_timeout,
                GoogleAuth::Bearer(Arc::new(token_client) as Arc<dyn TokenProvider>),
            )?;
            Ok(client.into_adapter())
        }
    }
}

fn settings_fields() -> Vec<ProviderSettingsField> {
    vec![
        enabled_field(),
        auth_mode_field(),
        project_id_field(),
        credentials_path_field(),
        edition_field(),
        location_field(),
        request_timeout_field(),
    ]
}

fn enabled_field() -> ProviderSettingsField {
    ProviderSettingsField {
        key: "enabled".to_owned(),
        label: "Enable Google Cloud Translation".to_owned(),
        description: None,
        placeholder: None,
        r#type: ProviderFieldType::Boolean,
        enum_options: None,
        required: false,
        group: ProviderFieldGroup::General,
        depends_on: None,
        validate: None,
    }
}

fn auth_mode_field() -> ProviderSettingsField {
    ProviderSettingsField {
        key: "authMode".to_owned(),
        label: "Authentication".to_owned(),
        description: Some(
            "How to authenticate with the Cloud Translation API. Service-account unlocks \
             Basic + Advanced; API key is v2 Basic only."
                .to_owned(),
        ),
        placeholder: None,
        r#type: ProviderFieldType::Enum,
        enum_options: Some(vec![
            ProviderFieldEnumOption {
                value: FileAuthMode::ServiceAccount.as_str().to_owned(),
                label: "Service account JSON".to_owned(),
            },
            ProviderFieldEnumOption {
                value: FileAuthMode::ApiKey.as_str().to_owned(),
                label: "API key (Basic / v2 only)".to_owned(),
            },
        ]),
        required: true,
        group: ProviderFieldGroup::General,
        depends_on: None,
        validate: None,
    }
}

fn project_id_field() -> ProviderSettingsField {
    ProviderSettingsField {
        key: "projectId".to_owned(),
        label: "Google Cloud project ID".to_owned(),
        description: Some("The GCP project that owns the Translation API usage.".to_owned()),
        placeholder: Some("my-gcp-project".to_owned()),
        r#type: ProviderFieldType::String,
        enum_options: None,
        required: true,
        group: ProviderFieldGroup::General,
        depends_on: None,
        validate: None,
    }
}

fn credentials_path_field() -> ProviderSettingsField {
    ProviderSettingsField {
        key: "credentialsJsonPath".to_owned(),
        label: "Service account credentials (JSON file)".to_owned(),
        description: Some(
            "Path to a service account JSON key file on this machine. The file is read only \
             in the main process and never sent to the renderer."
                .to_owned(),
        ),
        placeholder: None,
        r#type: ProviderFieldType::FilePath,
        enum_options: None,
        required: true,
        group: ProviderFieldGroup::General,
        depends_on: Some(ProviderFieldDependency {
            key: "authMode".to_owned(),
            equals: ProviderValue::text(FileAuthMode::ServiceAccount.as_str()),
        }),
        validate: Some(CredentialProfile::GoogleServiceAccount),
    }
}

fn edition_field() -> ProviderSettingsField {
    ProviderSettingsField {
        key: "edition".to_owned(),
        label: "API edition".to_owned(),
        description: None,
        placeholder: None,
        r#type: ProviderFieldType::Enum,
        enum_options: Some(vec![
            ProviderFieldEnumOption {
                value: FileEdition::Basic.as_str().to_owned(),
                label: "Basic (v2)".to_owned(),
            },
            ProviderFieldEnumOption {
                value: FileEdition::Advanced.as_str().to_owned(),
                label: "Advanced (v3) \u{2014} required for documents".to_owned(),
            },
        ]),
        required: true,
        group: ProviderFieldGroup::General,
        depends_on: Some(ProviderFieldDependency {
            key: "authMode".to_owned(),
            equals: ProviderValue::text(FileAuthMode::ServiceAccount.as_str()),
        }),
        validate: None,
    }
}

fn location_field() -> ProviderSettingsField {
    ProviderSettingsField {
        key: "location".to_owned(),
        label: "Location (Advanced only)".to_owned(),
        description: Some(
            "The GCP location for Advanced API calls, e.g. \"us-central1\".".to_owned(),
        ),
        placeholder: None,
        r#type: ProviderFieldType::String,
        enum_options: None,
        required: false,
        group: ProviderFieldGroup::General,
        depends_on: Some(ProviderFieldDependency {
            key: "edition".to_owned(),
            equals: ProviderValue::text(FileEdition::Advanced.as_str()),
        }),
        validate: None,
    }
}

fn request_timeout_field() -> ProviderSettingsField {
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
    }
}

fn secret_fields() -> Vec<ProviderSecretField> {
    vec![ProviderSecretField {
        key: "apiKey".to_owned(),
        label: "Google Cloud API key".to_owned(),
        description: Some(
            "Only used when Authentication is set to \"API key\". Basic/v2 only \u{2014} \
             document translation is unavailable in this mode."
                .to_owned(),
        ),
        placeholder: Some("AIza\u{2026}".to_owned()),
        required: false,
    }]
}
