use std::time::Duration;

use crate::error::{CoreError, ErrorCategory};
use crate::http::server::fake_server;
use crate::http::server_script::ScriptedResponse;

use super::test_support::build_api_key_adapter_with_timeout;

const SENTINEL_KEY: &str = "SENTINEL-SECRET-123";

fn assert_error_prefix(error: &CoreError, category: ErrorCategory, prefix: &str) {
    assert_eq!(error.category(), category);
    assert_eq!(error.error_name(), "AppError");
    assert!(
        error.parts().message.starts_with(prefix),
        "message {:?} must start with {prefix:?}",
        error.parts().message
    );
}

fn assert_every_error_text_omits_the_key(error: &CoreError) {
    let texts = [
        error.parts().message.clone(),
        error.parts().app_text.clone(),
        error.parts().detail.clone().unwrap_or_default(),
        error.rendered(),
        error.to_string(),
    ];
    for text in &texts {
        assert!(!text.contains(SENTINEL_KEY), "{text:?} leaks the api key");
        assert!(!text.contains("key="), "{text:?} leaks the key parameter");
    }
}

#[tokio::test]
async fn connect_failure_never_echoes_the_query_key() {
    let server = fake_server(vec![]).await;
    let base_url = server.base_url.clone();
    server.closed().await;
    let (adapter, _reads) = build_api_key_adapter_with_timeout(
        &base_url,
        Duration::from_secs(1),
        Some(SENTINEL_KEY),
        "",
    );
    let error = adapter.get_supported_languages().await.unwrap_err();
    assert_error_prefix(
        &error,
        ErrorCategory::EndpointUnreachable,
        "google: network error \u{2014} ",
    );
    assert_every_error_text_omits_the_key(&error);
}

#[tokio::test]
async fn timeout_never_echoes_the_query_key() {
    let server = fake_server(vec![
        ScriptedResponse::status(200)
            .json("{}")
            .delay(Duration::from_secs(2)),
    ])
    .await;
    let (adapter, _reads) = build_api_key_adapter_with_timeout(
        &server.base_url,
        Duration::from_millis(100),
        Some(SENTINEL_KEY),
        "",
    );
    let error = adapter.get_supported_languages().await.unwrap_err();
    assert_error_prefix(
        &error,
        ErrorCategory::EndpointUnreachable,
        "google: network error \u{2014} ",
    );
    assert_every_error_text_omits_the_key(&error);
}

#[tokio::test]
async fn interrupted_body_never_echoes_the_query_key() {
    let server = fake_server(vec![
        ScriptedResponse::status(200)
            .chunks(vec![b"{\"data\"".to_vec(), b":{}}".to_vec()])
            .close_early(),
    ])
    .await;
    let (adapter, _reads) = build_api_key_adapter_with_timeout(
        &server.base_url,
        Duration::from_secs(5),
        Some(SENTINEL_KEY),
        "",
    );
    let error = adapter.get_supported_languages().await.unwrap_err();
    assert_error_prefix(
        &error,
        ErrorCategory::EndpointUnreachable,
        "google: response interrupted \u{2014} ",
    );
    assert_every_error_text_omits_the_key(&error);
}
