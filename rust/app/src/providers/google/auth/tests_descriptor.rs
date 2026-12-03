use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::error::ErrorCategory;
use crate::http::server::fake_server;
use crate::http::server_script::ScriptedResponse;
use crate::providers::contract::{ProviderTranslationInput, TranslationProvider};
use crate::providers::descriptor::{AdapterDeps, SecretReader};
use crate::providers::google::descriptor::provider_descriptor;
use crate::providers::test_support::{FixedClock, NoopSleeper};
use crate::types::settings::{
    GoogleAuthMode, GoogleEdition, GoogleSettings, LibreSettings, ProvidersFile,
};
use crate::types::translation::SourceLanguageSelection;

use super::FAILED_TOKEN_APP_TEXT;
use super::NETWORK_ERROR_APP_TEXT;
use super::test_support::{test_key, write_credentials};

struct AdapterCase {
    adapter: Arc<dyn TranslationProvider>,
    _dir: tempfile::TempDir,
}

fn adapter_for_token_url(token_url: String, request_timeout_ms: u32) -> AdapterCase {
    let key = test_key();
    let dir = tempfile::tempdir().expect("temp dir");
    let credentials_path = write_credentials(dir.path(), &key);
    let get_secret: SecretReader = Arc::new(|_| Ok(None));
    let adapter = (provider_descriptor().create_adapter)(AdapterDeps {
        settings: ProvidersFile {
            google: GoogleSettings {
                enabled: true,
                auth_mode: GoogleAuthMode::ServiceAccount,
                project_id: "demo".to_owned(),
                credentials_json_path: credentials_path,
                api_key: None,
                edition: GoogleEdition::Basic,
                location: None,
                request_timeout_ms,
            },
            libretranslate: LibreSettings::default(),
        },
        get_secret,
        clock: Arc::new(FixedClock),
        sleeper: Arc::new(NoopSleeper),
        token_url_override: Some(token_url),
        api_base_url_override: Some("https://translation.invalid".to_owned()),
    })
    .expect("descriptor builds the adapter");
    AdapterCase { adapter, _dir: dir }
}

fn translate_input() -> ProviderTranslationInput {
    ProviderTranslationInput {
        text: "hello".to_owned(),
        source: SourceLanguageSelection::Auto,
        target_language: "de".to_owned(),
        format: None,
    }
}

#[tokio::test]
async fn service_account_token_refusal_surfaces_on_the_translate_call() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("free port");
    let port = listener.local_addr().expect("local addr").port();
    drop(listener);
    let case = adapter_for_token_url(format!("http://127.0.0.1:{port}/token"), 5_000);
    let error = case
        .adapter
        .translate_text(translate_input())
        .await
        .expect_err("token endpoint refused");
    assert_eq!(error.category(), ErrorCategory::EndpointUnreachable);
    assert!(
        error
            .message()
            .starts_with(&format!("{FAILED_TOKEN_APP_TEXT}{NETWORK_ERROR_APP_TEXT}")),
        "unexpected text: {error:?}"
    );
}

#[tokio::test]
async fn descriptor_settings_timeout_stops_the_token_request() {
    let late = || {
        ScriptedResponse::status(200)
            .json("{}")
            .delay(Duration::from_secs(10))
    };
    let server = fake_server(vec![late(), late(), late()]).await;
    let case = adapter_for_token_url(server.url_for("/token"), 250);
    let started = Instant::now();
    let error = case
        .adapter
        .translate_text(translate_input())
        .await
        .expect_err("token request timed out");
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "the configured timeout did not stop the request: elapsed {:?}",
        started.elapsed()
    );
    assert_eq!(error.category(), ErrorCategory::EndpointUnreachable);
    assert!(
        error
            .message()
            .starts_with(&format!("{FAILED_TOKEN_APP_TEXT}{NETWORK_ERROR_APP_TEXT}")),
        "unexpected text: {error:?}"
    );
    assert_eq!(server.request_count(), 3);
}
