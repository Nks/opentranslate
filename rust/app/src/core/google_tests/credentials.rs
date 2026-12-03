use serde_json::json;

use crate::http::server_script::ScriptedResponse;
use crate::providers::service_account_file;
use crate::types::secrets::SecretsSetRequest;

use super::{LANGUAGES_OK, google_core, google_core_with};

const TOKEN_OK: &str = r#"{"access_token":"fake-token","expires_in":3600,"token_type":"Bearer"}"#;

#[tokio::test]
async fn a_google_vault_key_is_read_once_under_the_api_key_field_and_reaches_the_query() {
    let harness = google_core(vec![]).await;
    let store: SecretsSetRequest =
        serde_json::from_value(json!({ "providerId": "google", "secret": "vault+key" }))
            .expect("set request");
    harness.core.secrets_set(&store).expect("store secret");
    harness.push(ScriptedResponse::status(200).json(LANGUAGES_OK));
    let response = harness.switch_google().await;
    assert_eq!(response.error, None);
    assert_eq!(
        harness.read_paths(),
        ["/languages?target=en&key=vault%2Bkey"]
    );
    assert_eq!(harness.vault_reads(), ["google".to_owned()]);
}

#[tokio::test]
async fn a_service_account_switch_through_the_core_mints_a_bearer_from_the_built_token_url() {
    let account = service_account_file();
    let harness = google_core_with(
        vec![],
        json!({
            "enabled": true,
            "authMode": "service-account",
            "projectId": "demo",
            "credentialsJsonPath": account.credentials_path,
            "apiKey": null,
            "edition": "basic",
            "location": null,
            "requestTimeoutMs": 15000,
        }),
    )
    .await;
    harness.push(ScriptedResponse::status(200).json(TOKEN_OK));
    harness.push(ScriptedResponse::status(200).json(LANGUAGES_OK));
    let response = harness.switch_google().await;
    assert_eq!(response.error, None);
    assert_eq!(response.languages.len(), 2);
    let requests = harness.server.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].path, "/token");
    assert!(requests[0].body_text().contains("assertion="));
    assert_eq!(requests[1].path, "/languages?target=en");
    assert_eq!(
        requests[1].header("authorization"),
        Some("Bearer fake-token")
    );
    assert_eq!(harness.vault_reads(), Vec::<String>::new());
}
