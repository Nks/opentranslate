use crate::error::ErrorCategory;
use crate::http::server::fake_server;
use crate::http::server_script::ScriptedResponse;
use crate::providers::contract::{DocumentTranslationInput, ProviderTranslationInput};
use crate::types::translation::SourceLanguageSelection;

use super::PRODUCTION_BASE_URL;
use super::test_support::{assert_error, build_api_key_adapter};

#[tokio::test]
async fn capabilities_are_static_and_make_no_requests_ipc_510() {
    let server = fake_server(vec![]).await;
    let (adapter, _reads) = build_api_key_adapter(&server.base_url, Some("k"), "");
    let capabilities = adapter.get_capabilities().await.unwrap();
    assert!(capabilities.text_translation);
    assert!(capabilities.language_detection);
    assert!(capabilities.supported_languages_discovery);
    assert!(!capabilities.document_translation);
    assert!(!adapter.supports_document_translation().await.unwrap());
    assert_eq!(server.request_count(), 0);
}

#[tokio::test]
async fn capabilities_derive_document_flag_from_the_support_function() {
    let server = fake_server(vec![]).await;
    let (adapter, _reads) = build_api_key_adapter(&server.base_url, None, "");
    let capabilities = adapter.get_capabilities().await.unwrap();
    assert_eq!(
        capabilities.document_translation,
        adapter.supports_document_translation().await.unwrap()
    );
    assert!(!capabilities.document_translation);
    assert_eq!(server.request_count(), 0);
}

#[tokio::test]
async fn document_methods_report_no_support_adapter_ts_47() {
    let server = fake_server(vec![]).await;
    let (adapter, _reads) = build_api_key_adapter(&server.base_url, None, "");
    let formats = adapter.get_supported_document_formats().await.unwrap();
    assert!(matches!(formats.as_slice(), []));
    let error = adapter
        .translate_document(DocumentTranslationInput {
            file_name: "report.pdf".to_owned(),
            content: vec![1, 2],
            source: SourceLanguageSelection::Auto,
            target_language: "es".to_owned(),
        })
        .await
        .unwrap_err();
    assert_eq!(error.category(), ErrorCategory::UnsupportedDocumentType);
    assert_eq!(
        error.parts().message,
        "provider \"google\" does not support document translation"
    );
    assert_eq!(server.request_count(), 0);
}

#[tokio::test]
async fn health_runs_languages_once_and_reports_the_outcome_ipc_506() {
    let ok_server = fake_server(vec![
        ScriptedResponse::status(200).json(r#"{"data":{"languages":[]}}"#),
        ScriptedResponse::status(500).text("<html>"),
    ])
    .await;
    let (adapter, _reads) = build_api_key_adapter(&ok_server.base_url, None, "");
    let healthy = adapter.get_health().await;
    assert!(healthy.ok);
    assert_eq!(healthy.details, None);
    let sick = adapter.get_health().await;
    assert!(!sick.ok);
    assert_eq!(sick.details.as_deref(), Some("google: http 500"));
    assert_eq!(ok_server.request_count(), 2);
}

#[tokio::test]
async fn http_errors_run_through_the_google_mapper_ipc_486() {
    let server = fake_server(vec![ScriptedResponse::status(400).json(
        r#"{"error":{"code":400,"message":"Language not supported","status":"INVALID_ARGUMENT"}}"#,
    )])
    .await;
    let (adapter, _reads) = build_api_key_adapter(&server.base_url, None, "");
    let error = adapter.get_supported_languages().await.unwrap_err();
    assert_error(
        &error,
        ErrorCategory::UnsupportedLanguage,
        "google: Language not supported",
    );
}

#[tokio::test]
async fn empty_translated_text_is_accepted_unlike_libre_trap_3() {
    let server = fake_server(vec![
        ScriptedResponse::status(200).json(r#"{"data":{"translations":[{"translatedText":""}]}}"#),
    ])
    .await;
    let (adapter, _reads) = build_api_key_adapter(&server.base_url, None, "");
    let output = adapter
        .translate_text(ProviderTranslationInput {
            text: "hola".to_owned(),
            source: SourceLanguageSelection::Auto,
            target_language: "es".to_owned(),
            format: None,
        })
        .await
        .unwrap();
    assert_eq!(output.translated_text, "");
    assert_eq!(output.detected_source_language, None);
    assert_eq!(output.provider, "google");
}

#[tokio::test]
async fn translated_text_is_forwarded_verbatim_trap_1() {
    let server = fake_server(vec![ScriptedResponse::status(200).json(
        r#"{"data":{"translations":[{"translatedText":"&#39;  spaced  &amp; text ","detectedSourceLanguage":"en"}]}}"#,
    )])
    .await;
    let (adapter, _reads) = build_api_key_adapter(&server.base_url, None, "");
    let output = adapter
        .translate_text(ProviderTranslationInput {
            text: "x".to_owned(),
            source: SourceLanguageSelection::Auto,
            target_language: "es".to_owned(),
            format: None,
        })
        .await
        .unwrap();
    assert_eq!(output.translated_text, "&#39;  spaced  &amp; text ");
    assert_eq!(output.detected_source_language.as_deref(), Some("en"));
}

#[test]
fn v2_base_url_is_the_fixed_production_host_ipc_425() {
    assert_eq!(
        PRODUCTION_BASE_URL,
        "https://translation.googleapis.com/language/translate/v2"
    );
}
