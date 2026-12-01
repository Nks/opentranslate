use super::test_support::{
    assert_error, build_adapter, libre_settings, request_paths, translation_input,
};
use crate::error::ErrorCategory;
use crate::http::MESSAGE_SEPARATOR;
use crate::http::server::fake_server;
use crate::http::server_script::ScriptedResponse;
use crate::types::translation::SourceLanguageSelection;

#[tokio::test]
async fn http_errors_keep_the_secret_out_of_every_text_ipc_597() {
    let server = fake_server(vec![
        ScriptedResponse::status(401).json(r#"{"error":"Invalid API key"}"#),
    ])
    .await;
    let (adapter, _reads) =
        build_adapter(libre_settings(&server.base_url), Some("SENSITIVE-6f1c2a7e"));
    let error = adapter
        .translate_text(translation_input(
            "x",
            SourceLanguageSelection::Auto,
            "es",
            None,
        ))
        .await
        .unwrap_err();
    assert_error(
        &error,
        ErrorCategory::AuthenticationFailure,
        &format!("libretranslate: http 401 {MESSAGE_SEPARATOR} Invalid API key"),
    );
    assert!(!error.parts().message.contains("SENSITIVE-6f1c2a7e"));
    assert!(
        !error
            .parts()
            .detail
            .as_deref()
            .is_some_and(|span| span.contains("SENSITIVE-6f1c2a7e"))
    );
}

#[tokio::test]
async fn document_rejection_on_translate_beats_the_status_map_ipc_854() {
    let server = fake_server(vec![
        ScriptedResponse::status(400)
            .json(r#"{"error":"Invalid request: file format not supported"}"#),
    ])
    .await;
    let (adapter, _reads) = build_adapter(libre_settings(&server.base_url), None);
    let error = adapter
        .translate_text(translation_input(
            "x",
            SourceLanguageSelection::Auto,
            "es",
            None,
        ))
        .await
        .unwrap_err();
    assert_eq!(error.category(), ErrorCategory::UnsupportedDocumentType);
}

#[tokio::test]
async fn languages_404_maps_to_endpoint_unreachable_ipc_845() {
    let server = fake_server(vec![ScriptedResponse::status(404).text("not found")]).await;
    let (adapter, _reads) = build_adapter(libre_settings(&server.base_url), None);
    let error = adapter.get_supported_languages().await.unwrap_err();
    assert_error(
        &error,
        ErrorCategory::EndpointUnreachable,
        &format!("libretranslate: http 404 {MESSAGE_SEPARATOR} not found"),
    );
}

#[tokio::test]
async fn health_wraps_the_languages_call_ipc_609() {
    let healthy = fake_server(vec![ScriptedResponse::status(200).json("[]")]).await;
    let (adapter, _reads) = build_adapter(libre_settings(&healthy.base_url), None);
    let status = adapter.get_health().await;
    assert!(status.ok);
    assert_eq!(status.details, None);

    let broken = fake_server(vec![
        ScriptedResponse::status(500).json(r#"{"error":"boom"}"#),
    ])
    .await;
    let (adapter, _reads) = build_adapter(libre_settings(&broken.base_url), None);
    let status = adapter.get_health().await;
    assert!(!status.ok);
    assert_eq!(
        status.details.as_deref(),
        Some(format!("libretranslate: http 500 {MESSAGE_SEPARATOR} boom").as_str())
    );
}

#[tokio::test]
async fn formats_404_is_empty_not_an_error_ipc_553() {
    let server = fake_server(vec![
        ScriptedResponse::status(404).text("Not Found"),
        ScriptedResponse::status(404).text("Not Found"),
    ])
    .await;
    let (adapter, _reads) = build_adapter(libre_settings(&server.base_url), None);
    assert_eq!(
        adapter.get_supported_document_formats().await.unwrap(),
        Vec::<String>::new()
    );
    assert!(!adapter.supports_document_translation().await.unwrap());
    assert_eq!(server.request_count(), 2);
}

#[tokio::test]
async fn formats_probe_normalizes_and_swallows_failures_ipc_589() {
    let server = fake_server(vec![
        ScriptedResponse::status(200)
            .json(r#"{"filesTranslation":true,"supportedFilesFormat":[".TXT","pdf"]}"#),
        ScriptedResponse::status(503).text("down"),
        ScriptedResponse::status(503).text("down"),
    ])
    .await;
    let (adapter, _reads) = build_adapter(libre_settings(&server.base_url), None);
    assert_eq!(
        adapter.get_supported_document_formats().await.unwrap(),
        [".txt", ".pdf"]
    );
    let error = adapter.get_supported_document_formats().await.unwrap_err();
    assert_eq!(error.category(), ErrorCategory::EndpointUnreachable);
    assert!(!adapter.supports_document_translation().await.unwrap());
}

#[tokio::test]
async fn capabilities_and_switch_shape_reprobe_every_call_ipc_611() {
    let server = fake_server(vec![
        ScriptedResponse::status(200).json(r#"[{"code":"en","name":"English"}]"#),
        ScriptedResponse::status(200)
            .json(r#"{"filesTranslation":true,"supportedFilesFormat":["txt"]}"#),
        ScriptedResponse::status(200).json(r#"{"supportedFilesFormat":["txt"]}"#),
    ])
    .await;
    let (adapter, reads) = build_adapter(libre_settings(&server.base_url), None);
    adapter.get_supported_languages().await.unwrap();
    let capabilities = adapter.get_capabilities().await.unwrap();
    assert!(capabilities.text_translation);
    assert!(capabilities.language_detection);
    assert!(capabilities.supported_languages_discovery);
    assert!(capabilities.document_translation);
    adapter.get_capabilities().await.unwrap();
    assert_eq!(
        request_paths(&server),
        [
            "/languages".to_owned(),
            "/frontend/settings".to_owned(),
            "/frontend/settings".to_owned(),
        ]
    );
    assert_eq!(*reads.lock().unwrap(), 0);
}
