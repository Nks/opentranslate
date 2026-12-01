use std::sync::Arc;
use std::sync::atomic::Ordering;

use crate::error::ErrorCategory;
use crate::http::server::fake_server;
use crate::http::server_script::ScriptedResponse;
use crate::providers::contract::ProviderTranslationInput;
use crate::types::translation::SourceLanguageSelection;

use super::test_support::{
    FailingBearer, StaticBearer, assert_error, build_api_key_adapter, build_bearer_adapter,
};

const LANGUAGES_OK: &str = r#"{"data":{"languages":[{"language":"en","name":"English"}]}}"#;
const DETECT_OK: &str = r#"{"data":{"detections":[[{"language":"en"}]]}}"#;
const TRANSLATE_OK: &str = r#"{"data":{"translations":[{"translatedText":"hola"}]}}"#;

fn translation_input(
    text: &str,
    source: SourceLanguageSelection,
    target_language: &str,
    format: Option<String>,
) -> ProviderTranslationInput {
    ProviderTranslationInput {
        text: text.to_owned(),
        source,
        target_language: target_language.to_owned(),
        format,
    }
}

fn paths_and_bodies(server: &crate::http::server::FakeServer) -> Vec<String> {
    server
        .requests()
        .iter()
        .map(|request| format!("{} {}", request.path, request.body_text()))
        .collect()
}

#[tokio::test]
async fn api_key_query_encodes_like_encodeuricomponent_ipc_806() {
    let server = fake_server(vec![ScriptedResponse::status(200).json(LANGUAGES_OK)]).await;
    let (adapter, _reads) = build_api_key_adapter(&server.base_url, Some("AIza+X y*'"), "");
    adapter.get_supported_languages().await.unwrap();
    let request = &server.requests()[0];
    assert_eq!(request.method, "GET");
    assert_eq!(request.path, "/languages?target=en&key=AIza%2BX%20y*%27");
    assert_eq!(request.header("accept"), Some("application/json"));
    assert_eq!(request.header("authorization"), None);
}

#[tokio::test]
async fn vault_key_wins_and_is_read_once_per_adapter_ipc_449() {
    let server = fake_server(vec![
        ScriptedResponse::status(200).json(LANGUAGES_OK),
        ScriptedResponse::status(200).json(DETECT_OK),
        ScriptedResponse::status(200).json(TRANSLATE_OK),
    ])
    .await;
    let (adapter, reads) = build_api_key_adapter(&server.base_url, Some("vault-k"), "inline-k");
    adapter.get_supported_languages().await.unwrap();
    adapter.detect_language("x").await.unwrap();
    adapter
        .translate_text(translation_input(
            "hi",
            SourceLanguageSelection::Auto,
            "es",
            None,
        ))
        .await
        .unwrap();
    assert_eq!(*reads.lock().unwrap(), 1);
    assert_eq!(
        paths_and_bodies(&server),
        [
            "/languages?target=en&key=vault-k ".to_owned(),
            "/detect?key=vault-k q=x".to_owned(),
            "/?key=vault-k q=hi&target=es&format=text".to_owned(),
        ]
    );
}

#[tokio::test]
async fn vault_is_not_read_before_the_first_request_ipc_449() {
    let server = fake_server(vec![]).await;
    let (_adapter, reads) = build_api_key_adapter(&server.base_url, Some("k"), "");
    assert_eq!(*reads.lock().unwrap(), 0);
}

#[tokio::test]
async fn empty_vault_falls_back_to_the_inline_key_adapter_47() {
    let server = fake_server(vec![
        ScriptedResponse::status(200).json(LANGUAGES_OK),
        ScriptedResponse::status(200).json(LANGUAGES_OK),
    ])
    .await;
    let (empty_vault, _reads) = build_api_key_adapter(&server.base_url, Some(""), "inline-k");
    empty_vault.get_supported_languages().await.unwrap();
    let (missing_vault, _reads) = build_api_key_adapter(&server.base_url, None, "inline-k");
    missing_vault.get_supported_languages().await.unwrap();
    assert_eq!(
        server
            .requests()
            .iter()
            .map(|request| request.path.clone())
            .collect::<Vec<String>>(),
        [
            "/languages?target=en&key=inline-k".to_owned(),
            "/languages?target=en&key=inline-k".to_owned(),
        ]
    );
}

#[tokio::test]
async fn no_credentials_at_all_sends_neither_key_nor_bearer_trap_15() {
    let server = fake_server(vec![ScriptedResponse::status(200).json(LANGUAGES_OK)]).await;
    let (adapter, _reads) = build_api_key_adapter(&server.base_url, None, "");
    adapter.get_supported_languages().await.unwrap();
    let request = &server.requests()[0];
    assert_eq!(request.path, "/languages?target=en");
    assert_eq!(request.header("authorization"), None);
}

#[tokio::test]
async fn detect_sends_form_q_with_search_param_encoding_ipc_545() {
    let server = fake_server(vec![ScriptedResponse::status(200).json(DETECT_OK)]).await;
    let (adapter, _reads) = build_api_key_adapter(&server.base_url, None, "");
    adapter.detect_language("a+b").await.unwrap();
    let request = &server.requests()[0];
    assert_eq!(request.method, "POST");
    assert_eq!(request.path, "/detect");
    assert_eq!(request.body_text(), "q=a%2Bb");
    assert_eq!(
        request.header("content-type"),
        Some("application/x-www-form-urlencoded")
    );
}

#[tokio::test]
async fn translate_body_order_is_q_target_format_source_last_trap_7() {
    let server = fake_server(vec![
        ScriptedResponse::status(200).json(TRANSLATE_OK),
        ScriptedResponse::status(200).json(TRANSLATE_OK),
        ScriptedResponse::status(200).json(TRANSLATE_OK),
    ])
    .await;
    let (adapter, _reads) = build_api_key_adapter(&server.base_url, Some("k"), "");
    adapter
        .translate_text(translation_input(
            "hi",
            SourceLanguageSelection::Auto,
            "es",
            None,
        ))
        .await
        .unwrap();
    adapter
        .translate_text(translation_input(
            "hi",
            SourceLanguageSelection::Explicit {
                code: "de".to_owned(),
            },
            "fr",
            Some("html".to_owned()),
        ))
        .await
        .unwrap();
    adapter
        .translate_text(translation_input(
            "hi",
            SourceLanguageSelection::Auto,
            "es",
            Some(String::new()),
        ))
        .await
        .unwrap();
    assert_eq!(
        server
            .requests()
            .iter()
            .map(|request| (request.path.clone(), request.body_text()))
            .collect::<Vec<(String, String)>>(),
        [
            (
                "/?key=k".to_owned(),
                "q=hi&target=es&format=text".to_owned()
            ),
            (
                "/?key=k".to_owned(),
                "q=hi&target=fr&format=html&source=de".to_owned()
            ),
            ("/?key=k".to_owned(), "q=hi&target=es&format=".to_owned()),
        ]
    );
}

#[tokio::test]
async fn service_account_sends_a_bearer_header_on_every_request_ipc_431() {
    let server = fake_server(vec![
        ScriptedResponse::status(200).json(LANGUAGES_OK),
        ScriptedResponse::status(200).json(DETECT_OK),
    ])
    .await;
    let bearer = StaticBearer::new("tok");
    let adapter = build_bearer_adapter(&server.base_url, bearer.clone());
    adapter.get_supported_languages().await.unwrap();
    adapter.detect_language("x").await.unwrap();
    for request in server.requests() {
        assert_eq!(request.header("authorization"), Some("Bearer tok"));
        assert!(!request.path.contains("key="), "path: {}", request.path);
    }
    assert_eq!(bearer.calls.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn token_failure_prevents_the_translation_request_ipc_434() {
    let server = fake_server(vec![ScriptedResponse::status(200).json(LANGUAGES_OK)]).await;
    let adapter = build_bearer_adapter(&server.base_url, Arc::new(FailingBearer));
    let error = adapter.get_supported_languages().await.unwrap_err();
    assert_error(
        &error,
        ErrorCategory::AuthenticationFailure,
        "google: failed to obtain access token \u{2014} invalid_grant: Provided JWT is invalid",
    );
    assert_eq!(server.request_count(), 0);
}
