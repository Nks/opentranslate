mod core_support;

use core_support::fake_provider::Reply;
use core_support::{
    ProviderHarness, both_providers, core_harness, language_request, provider_harness, request,
    settings_providers_patch, switch_libre_ok, switch_request, translate_input,
};
use opentranslate_core::CoreError;
use serde_json::json;

fn assert_app_error(error: &CoreError, category_id: &str, message: &str) {
    assert_eq!(error.category_id(), category_id);
    assert_eq!(error.error_name(), "AppError");
    assert_eq!(error.parts().message, message);
    assert_eq!(error.parts().app_text, message);
    assert_eq!(error.parts().detail, None);
}

async fn with_libre() -> ProviderHarness {
    let harness = provider_harness(vec![], both_providers).await;
    switch_libre_ok(&harness).await;
    harness
}

async fn libre_translate_error(reply: Reply) -> CoreError {
    let harness = with_libre().await;
    harness.provider.push(reply);
    harness
        .core
        .translate(&translate_input("hi"))
        .await
        .unwrap_err()
}

async fn libre_detect_error(reply: Reply) -> CoreError {
    let harness = with_libre().await;
    harness.provider.push(reply);
    harness.core.detect("hi".to_owned()).await.unwrap_err()
}

#[tokio::test]
async fn unknown_provider_texts_render_the_coerced_id() {
    let harness = provider_harness(vec![], both_providers).await;
    let missing = harness
        .core
        .provider_switch(&request(json!({})))
        .await
        .unwrap_err();
    assert_app_error(
        &missing,
        "internal_app_error",
        "unknown provider \"undefined\"",
    );
    let number = harness
        .core
        .provider_switch(&request(json!({ "providerId": 42 })))
        .await
        .unwrap_err();
    assert_app_error(&number, "internal_app_error", "unknown provider \"42\"");
    let object = harness
        .core
        .provider_switch(&request(json!({ "providerId": {"a": 1} })))
        .await
        .unwrap_err();
    assert_app_error(
        &object,
        "internal_app_error",
        "unknown provider \"[object Object]\"",
    );
    assert_eq!(harness.provider.request_count(), 0);
}

#[tokio::test]
async fn channels_reject_before_any_provider_is_switched() {
    let harness = core_harness();
    harness.core.translate_cancel();
    let translate = harness
        .core
        .translate(&translate_input("hi"))
        .await
        .unwrap_err();
    assert_app_error(
        &translate,
        "internal_app_error",
        "no active provider adapter \u{2014} call setAdapter before translate",
    );
    let detect = harness.core.detect("hi".to_owned()).await.unwrap_err();
    assert_app_error(
        &detect,
        "internal_app_error",
        "no active provider adapter \u{2014} call setAdapter before detect",
    );
}

#[tokio::test]
async fn libre_http_statuses_map_with_the_body_detail_line() {
    let rate_limited =
        libre_translate_error(Reply::json(429, r#"{"error":"Too Many Requests"}"#)).await;
    assert_app_error(
        &rate_limited,
        "rate_limited",
        "libretranslate: http 429 \u{2014} Too Many Requests",
    );
    let rejection =
        libre_translate_error(Reply::json(400, r#"{"error":"File format not supported"}"#)).await;
    assert_app_error(
        &rejection,
        "unsupported_document_type",
        "libretranslate: http 400 \u{2014} File format not supported",
    );
    let not_found = libre_translate_error(Reply::json(404, "[]")).await;
    assert_app_error(
        &not_found,
        "endpoint_unreachable",
        "libretranslate: http 404 \u{2014} unknown",
    );
}

#[tokio::test]
async fn libre_missing_field_rows_come_back_verbatim() {
    let empty_detect = libre_detect_error(Reply::json(200, "[]")).await;
    assert_app_error(
        &empty_detect,
        "invalid_provider_response",
        "libretranslate: /detect response must be a non-empty array",
    );
    let blank_detect = libre_detect_error(Reply::json(200, "[{\"language\":\"\"}]")).await;
    assert_app_error(
        &blank_detect,
        "invalid_provider_response",
        "libretranslate: /detect response missing language field",
    );
    let hollow_translate = libre_translate_error(Reply::json(200, "{}")).await;
    assert_app_error(
        &hollow_translate,
        "invalid_provider_response",
        "libretranslate: /translate response missing translatedText",
    );
}

#[tokio::test]
async fn a_bad_language_array_lands_in_the_switch_error_field() {
    let harness = provider_harness(vec![], both_providers).await;
    harness.provider.push(Reply::json(200, "{}"));
    harness
        .provider
        .push(Reply::json(200, r#"{"filesTranslation":false}"#));
    let response = harness
        .core
        .provider_switch(&switch_request("libretranslate"))
        .await
        .unwrap();
    assert_eq!(
        response.error.as_deref(),
        Some("libretranslate: /languages response must be an array")
    );
    assert!(response.languages.is_empty());
    assert_eq!(
        serde_json::to_value(&response.capabilities).unwrap(),
        json!({
            "textTranslation": false, "languageDetection": false,
            "supportedLanguagesDiscovery": false, "documentTranslation": false
        })
    );
}

#[tokio::test]
async fn normalize_language_plain_errors_propagate_from_a_refresh() {
    let harness = provider_harness(vec![], both_providers).await;
    harness.provider.push(Reply::json(200, "[]"));
    harness
        .provider
        .push(Reply::json(200, r#"{"filesTranslation":false}"#));
    harness
        .core
        .provider_switch(&switch_request("libretranslate"))
        .await
        .unwrap();
    harness
        .provider
        .push(Reply::json(200, r#"[{"code":"  ","name":"English"}]"#));
    let code = harness
        .core
        .language_list(&language_request("libretranslate"))
        .await
        .unwrap_err();
    assert_eq!(code.category_id(), "unknown");
    assert_eq!(code.error_name(), "Error");
    assert_eq!(
        code.parts().message,
        "normalizeLanguage: providerCode must be non-empty"
    );
    harness
        .provider
        .push(Reply::json(200, r#"[{"code":"en","name":" \t "}]"#));
    let name = harness
        .core
        .language_list(&language_request("libretranslate"))
        .await
        .unwrap_err();
    assert_eq!(
        name.parts().message,
        "normalizeLanguage: name must be non-empty"
    );
    assert_eq!(name.error_name(), "Error");
}

#[tokio::test]
async fn redirects_are_refused_with_the_settings_hint() {
    let redirect = libre_translate_error(
        Reply::json(302, "{}").header("location", "http://127.0.0.1:9/final"),
    )
    .await;
    assert_app_error(
        &redirect,
        "endpoint_unreachable",
        "libretranslate: endpoint answered with a redirect (HTTP 302) \u{2014} \
         Redirects are not followed; use the final URL as the endpoint in Settings.",
    );
}

#[tokio::test]
async fn malformed_and_oversized_success_bodies_are_refused() {
    let bad_json = libre_translate_error(Reply::json(200, "not json")).await;
    assert_app_error(
        &bad_json,
        "invalid_provider_response",
        "libretranslate: response body is not valid JSON",
    );
    let oversized =
        libre_translate_error(Reply::raw(200, "application/json", vec![b'x'; 1_048_577])).await;
    assert_app_error(
        &oversized,
        "invalid_provider_response",
        "libretranslate: response body exceeds 1048576 bytes",
    );
}

#[tokio::test]
async fn transport_failures_split_app_text_and_detail() {
    let harness = with_libre().await;
    let closed = settings_providers_patch(json!({
        "libretranslate": core_support::libre_slice("http://127.0.0.1:9"),
    }));
    harness.core.settings_update(&closed).unwrap();
    harness
        .core
        .provider_switch(&switch_request("libretranslate"))
        .await
        .unwrap();
    let error = harness
        .core
        .translate(&translate_input("hi"))
        .await
        .unwrap_err();
    assert_eq!(error.category_id(), "endpoint_unreachable");
    assert_eq!(error.error_name(), "AppError");
    assert_eq!(
        error.parts().app_text,
        "libretranslate: network error \u{2014} "
    );
    let detail = error.parts().detail.as_ref().expect("transport detail");
    assert_ne!(detail, "");
}
