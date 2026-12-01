use super::test_support::{
    assert_error, build_adapter, libre_settings, request_bodies, request_paths, translation_input,
};
use crate::error::ErrorCategory;
use crate::http::server::fake_server;
use crate::http::server_script::ScriptedResponse;
use crate::types::js_number::JsNumber;
use crate::types::translation::SourceLanguageSelection;

#[tokio::test]
async fn languages_is_an_unkeyed_get_with_json_accept_ipc_544() {
    let server = fake_server(vec![ScriptedResponse::status(200).json(
        r#"[{"code":" en ","name":"  English","targets":["de"]},{"code":"de","name":"German"}]"#,
    )])
    .await;
    let (adapter, reads) = build_adapter(libre_settings(&server.base_url), Some("unused"));
    let languages = adapter.get_supported_languages().await.unwrap();
    assert_eq!(languages[0].code, "en");
    assert_eq!(languages[0].name, "English");
    assert_eq!(languages[1].code, "de");
    let request = &server.requests()[0];
    assert_eq!(request.method, "GET");
    assert_eq!(request.path, "/languages");
    assert_eq!(request.header("accept"), Some("application/json"));
    assert_eq!(*reads.lock().unwrap(), 0);
}

#[tokio::test]
async fn endpoint_keeps_only_a_trailing_slash_stripped_ipc_529() {
    let server = fake_server(vec![ScriptedResponse::status(200).json("[]")]).await;
    let (adapter, _reads) = build_adapter(libre_settings(&format!("{}/", server.base_url)), None);
    adapter.get_supported_languages().await.unwrap();
    assert_eq!(request_paths(&server), ["/languages".to_owned()]);
}

#[tokio::test]
async fn detect_sends_urlencoded_q_and_maps_first_row_ipc_545() {
    let server = fake_server(vec![
        ScriptedResponse::status(200).json(r#"[{"language":"en","confidence":0.9}]"#),
    ])
    .await;
    let (adapter, reads) = build_adapter(libre_settings(&server.base_url), None);
    let detection = adapter.detect_language("hello world").await.unwrap();
    assert_eq!(detection.detected_language, "en");
    assert_eq!(detection.confidence, Some(JsNumber::new(0.9)));
    let request = &server.requests()[0];
    assert_eq!(request.method, "POST");
    assert_eq!(request.path, "/detect");
    assert_eq!(
        request.header("content-type"),
        Some("application/x-www-form-urlencoded")
    );
    assert_eq!(request.body_text(), "q=hello+world");
    assert_eq!(*reads.lock().unwrap(), 1);
}

#[tokio::test]
async fn detect_encodes_plus_and_appends_the_key_last_ipc_545() {
    let server = fake_server(vec![
        ScriptedResponse::status(200).json(r#"[{"language":"en"}]"#),
    ])
    .await;
    let (adapter, _reads) = build_adapter(libre_settings(&server.base_url), Some("secret+key"));
    adapter.detect_language("a+b").await.unwrap();
    assert_eq!(
        request_bodies(&server),
        ["q=a%2Bb&api_key=secret%2Bkey".to_owned()]
    );
}

#[tokio::test]
async fn empty_vault_value_is_never_sent_as_api_key_ipc_540() {
    let server = fake_server(vec![
        ScriptedResponse::status(200).json(r#"[{"language":"en"}]"#),
    ])
    .await;
    let (adapter, _reads) = build_adapter(libre_settings(&server.base_url), Some(""));
    adapter.detect_language("x").await.unwrap();
    assert_eq!(request_bodies(&server), ["q=x".to_owned()]);
}

#[tokio::test]
async fn translate_form_order_is_q_source_target_format_ipc_548() {
    let server = fake_server(vec![
        ScriptedResponse::status(200).json(r#"{"translatedText":"hola"}"#),
        ScriptedResponse::status(200).json(r#"{"translatedText":"hola"}"#),
        ScriptedResponse::status(200).json(r#"{"translatedText":"hola"}"#),
    ])
    .await;
    let (adapter, reads) = build_adapter(libre_settings(&server.base_url), None);
    adapter
        .translate_text(translation_input(
            "hello",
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
        request_bodies(&server),
        [
            "q=hello&source=auto&target=es&format=text".to_owned(),
            "q=hi&source=de&target=fr&format=html".to_owned(),
            "q=hi&source=auto&target=es&format=".to_owned(),
        ]
    );
    assert_eq!(*reads.lock().unwrap(), 3);
}

#[tokio::test]
async fn translate_reads_the_vault_before_every_post_ipc_835() {
    let server = fake_server(vec![
        ScriptedResponse::status(200).json(r#"{"translatedText":"hola"}"#),
        ScriptedResponse::status(200).json(r#"{"translatedText":"hola"}"#),
    ])
    .await;
    let (adapter, reads) = build_adapter(libre_settings(&server.base_url), Some("k"));
    for _ in 0..2 {
        adapter
            .translate_text(translation_input(
                "x",
                SourceLanguageSelection::Auto,
                "es",
                None,
            ))
            .await
            .unwrap();
    }
    assert_eq!(*reads.lock().unwrap(), 2);
    assert_eq!(
        request_bodies(&server)[0],
        "q=x&source=auto&target=es&format=text&api_key=k".to_owned()
    );
}

#[tokio::test]
async fn translate_output_carries_provider_and_detected_source_ipc_583() {
    let server =
        fake_server(vec![ScriptedResponse::status(200).json(
            r#"{"translatedText":"hola","detectedLanguage":{"language":"en"}}"#,
        )])
        .await;
    let (adapter, _reads) = build_adapter(libre_settings(&server.base_url), None);
    let output = adapter
        .translate_text(translation_input(
            "hello",
            SourceLanguageSelection::Auto,
            "es",
            None,
        ))
        .await
        .unwrap();
    assert_eq!(output.translated_text, "hola");
    assert_eq!(output.detected_source_language.as_deref(), Some("en"));
    assert_eq!(output.provider, "libretranslate");
}

#[tokio::test]
async fn unparseable_success_body_is_invalid_provider_response() {
    let server = fake_server(vec![ScriptedResponse::status(200).text("<html>")]).await;
    let (adapter, _reads) = build_adapter(libre_settings(&server.base_url), None);
    let error = adapter.get_supported_languages().await.unwrap_err();
    assert_error(
        &error,
        ErrorCategory::InvalidProviderResponse,
        "libretranslate: response body is not valid JSON",
    );
}
