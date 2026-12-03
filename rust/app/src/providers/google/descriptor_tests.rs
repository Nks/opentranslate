use std::sync::Arc;

use serde_json::Value;

use crate::http::server::fake_server;
use crate::http::server_script::ScriptedResponse;
use crate::providers::descriptor::{AdapterDeps, SecretReader};
use crate::providers::test_support::{FixedClock, NoopSleeper};
use crate::types::settings::{
    GoogleAuthMode as FileAuthMode, GoogleEdition, GoogleSettings, LibreSettings, ProvidersFile,
};

use super::provider_descriptor;
use super::test_support::service_account_file;

const IPC_TRANSLATION_638_681_GOOGLE_DTO: &str = r#"{
  "id": "google",
  "displayName": "Google Cloud Translation",
  "description": "Official Google Cloud Translation API. Supports Basic (v2) and Advanced (v3) editions; Advanced is required for document translation. Authentication is either a service-account JSON key or a v2 API key.",
  "settingsFields": [
    { "key": "enabled", "label": "Enable Google Cloud Translation", "type": "boolean", "required": false, "group": "general" },
    { "key": "authMode", "label": "Authentication", "description": "How to authenticate with the Cloud Translation API. Service-account unlocks Basic + Advanced; API key is v2 Basic only.", "type": "enum", "enumOptions": [ { "value": "service-account", "label": "Service account JSON" }, { "value": "api-key", "label": "API key (Basic / v2 only)" } ], "required": true, "group": "general" },
    { "key": "projectId", "label": "Google Cloud project ID", "description": "The GCP project that owns the Translation API usage.", "type": "string", "required": true, "group": "general", "placeholder": "my-gcp-project" },
    { "key": "credentialsJsonPath", "label": "Service account credentials (JSON file)", "description": "Path to a service account JSON key file on this machine. The file is read only in the main process and never sent to the renderer.", "type": "file-path", "required": true, "group": "general", "dependsOn": { "key": "authMode", "equals": "service-account" }, "validate": "google-service-account" },
    { "key": "edition", "label": "API edition", "type": "enum", "enumOptions": [ { "value": "basic", "label": "Basic (v2)" }, { "value": "advanced", "label": "Advanced (v3) — required for documents" } ], "required": true, "group": "general", "dependsOn": { "key": "authMode", "equals": "service-account" } },
    { "key": "location", "label": "Location (Advanced only)", "description": "The GCP location for Advanced API calls, e.g. \"us-central1\".", "type": "string", "required": false, "group": "general", "dependsOn": { "key": "edition", "equals": "advanced" } },
    { "key": "requestTimeoutMs", "label": "Request timeout (milliseconds)", "type": "number", "required": true, "group": "advanced" }
  ],
  "secretFields": [
    { "key": "apiKey", "label": "Google Cloud API key", "description": "Only used when Authentication is set to \"API key\". Basic/v2 only — document translation is unavailable in this mode.", "placeholder": "AIza…", "required": false }
  ]
}"#;

const ACCESS_TOKEN: &str = "ya29.registry-access-token";
const LANGUAGES_OK: &str = r#"{"data":{"languages":[{"language":"en","name":"English"}]}}"#;

fn anonymous_secret() -> SecretReader {
    Arc::new(|_field: &str| Ok(None))
}

fn injected_deps(settings: GoogleSettings) -> AdapterDeps {
    AdapterDeps {
        settings: ProvidersFile {
            google: settings,
            libretranslate: LibreSettings::default(),
        },
        get_secret: anonymous_secret(),
        clock: Arc::new(FixedClock),
        sleeper: Arc::new(NoopSleeper),
        token_url_override: None,
        api_base_url_override: None,
    }
}

fn api_key_settings() -> GoogleSettings {
    GoogleSettings {
        enabled: true,
        auth_mode: FileAuthMode::ApiKey,
        project_id: "demo".to_owned(),
        credentials_json_path: String::new(),
        api_key: None,
        edition: GoogleEdition::Basic,
        location: None,
        request_timeout_ms: 15_000,
    }
}

fn service_account_settings(credentials_path: &str) -> GoogleSettings {
    GoogleSettings {
        enabled: true,
        auth_mode: FileAuthMode::ServiceAccount,
        project_id: "demo".to_owned(),
        credentials_json_path: credentials_path.to_owned(),
        api_key: None,
        edition: GoogleEdition::Basic,
        location: None,
        request_timeout_ms: 15_000,
    }
}

#[test]
fn descriptor_dto_matches_the_inventory_verbatim_ipc_638() {
    let dto = provider_descriptor().dto();
    let expected: Value = serde_json::from_str(IPC_TRANSLATION_638_681_GOOGLE_DTO).unwrap();
    assert_eq!(serde_json::to_value(dto).unwrap(), expected);
}

#[test]
fn create_adapter_builds_the_api_key_mode() {
    let deps = injected_deps(api_key_settings());
    let adapter = (provider_descriptor().create_adapter)(deps).unwrap();
    assert_eq!(adapter.id(), "google");
}

#[test]
fn create_adapter_builds_the_service_account_mode() {
    let deps = injected_deps(service_account_settings("/keys/sa.json"));
    let adapter = (provider_descriptor().create_adapter)(deps).unwrap();
    assert_eq!(adapter.id(), "google");
}

#[test]
fn create_adapter_builds_from_a_default_slice_without_reaching_the_network() {
    let adapter = (provider_descriptor().create_adapter)(injected_deps(GoogleSettings::default()))
        .expect("typed slice always builds");
    assert_eq!(adapter.id(), "google");
}

#[tokio::test]
async fn service_account_adapter_from_the_registry_sends_a_locally_minted_bearer() {
    let account = service_account_file();
    let server = fake_server(vec![
        ScriptedResponse::status(200).json(&format!(
            "{{\"access_token\":\"{ACCESS_TOKEN}\",\"expires_in\":3600,\"token_type\":\"Bearer\"}}"
        )),
        ScriptedResponse::status(200).json(LANGUAGES_OK),
    ])
    .await;
    let mut deps = injected_deps(service_account_settings(&account.credentials_path));
    deps.token_url_override = Some(server.url_for("/token"));
    deps.api_base_url_override = Some(server.base_url.clone());

    let adapter = (provider_descriptor().create_adapter)(deps).unwrap();
    let languages = adapter.get_supported_languages().await.unwrap();
    assert_eq!(languages.len(), 1);

    let requests = server.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].method, "POST");
    assert_eq!(requests[0].path, "/token");
    assert!(requests[0].body_text().contains("assertion="));
    assert_eq!(requests[1].path, "/languages?target=en");
    assert_eq!(
        requests[1].header("authorization"),
        Some(format!("Bearer {ACCESS_TOKEN}").as_str())
    );
}
