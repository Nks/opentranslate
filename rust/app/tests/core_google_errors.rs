mod core_support;

use core_support::fake_provider::Reply;
use core_support::{
    ProviderHarness, both_providers, provider_harness, service_account_file,
    switch_google_api_key_ok, translate_input,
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

fn assert_detail_error(
    error: &CoreError,
    category_id: &str,
    message: &str,
    app_text: &str,
    detail: &str,
) {
    assert_eq!(error.category_id(), category_id);
    assert_eq!(error.error_name(), "AppError");
    assert_eq!(error.parts().message, message);
    assert_eq!(error.parts().app_text, app_text);
    assert_eq!(error.parts().detail.as_deref(), Some(detail));
}

async fn with_google() -> ProviderHarness {
    let harness = provider_harness(vec![], both_providers).await;
    switch_google_api_key_ok(&harness).await;
    harness
}

async fn google_translate_error(body: &str) -> CoreError {
    let harness = with_google().await;
    harness.provider.push(Reply::json(200, body));
    harness
        .core
        .translate(&translate_input("hi"))
        .await
        .unwrap_err()
}

async fn google_detect_error(body: &str) -> CoreError {
    let harness = with_google().await;
    harness.provider.push(Reply::json(200, body));
    harness.core.detect("hi".to_owned()).await.unwrap_err()
}

#[tokio::test]
async fn a_google_languages_body_without_data_fails_the_switch() {
    let harness = provider_harness(vec![], both_providers).await;
    harness.provider.push(Reply::json(200, "{}"));
    let response = harness
        .core
        .provider_switch(&core_support::switch_request("google"))
        .await
        .unwrap();
    assert_eq!(
        response.error.as_deref(),
        Some("google: /v2/languages response missing data.languages")
    );
    assert!(response.languages.is_empty());
}

#[tokio::test]
async fn google_names_that_are_blank_fail_language_normalization() {
    let harness = provider_harness(vec![], both_providers).await;
    harness.provider.push(Reply::json(
        200,
        r#"{"data":{"languages":[{"language":"en","name":" "}]}}"#,
    ));
    let response = harness
        .core
        .provider_switch(&core_support::switch_request("google"))
        .await
        .unwrap();
    assert_eq!(
        response.error.as_deref(),
        Some("normalizeLanguage: name must be non-empty")
    );
}

#[tokio::test]
async fn google_missing_data_rows_come_back_verbatim() {
    let hollow = google_translate_error("{}").await;
    assert_app_error(
        &hollow,
        "invalid_provider_response",
        "google: /v2 response missing data.translations",
    );
    let empty_rows = google_translate_error(r#"{"data":{"translations":[]}}"#).await;
    assert_app_error(
        &empty_rows,
        "invalid_provider_response",
        "google: /v2 response missing data.translations",
    );
    let no_text = google_translate_error(r#"{"data":{"translations":[{}]}}"#).await;
    assert_app_error(
        &no_text,
        "invalid_provider_response",
        "google: /v2 translation entry missing translatedText",
    );
    let no_detections = google_detect_error("{}").await;
    assert_app_error(
        &no_detections,
        "invalid_provider_response",
        "google: /v2/detect response missing detections",
    );
    let empty_row = google_detect_error(r#"{"data":{"detections":[[]]}}"#).await;
    assert_app_error(
        &empty_row,
        "invalid_provider_response",
        "google: /v2/detect row empty",
    );
    let no_language =
        google_detect_error(r#"{"data":{"detections":[[{"confidence":0.5}]]}}"#).await;
    assert_app_error(
        &no_language,
        "invalid_provider_response",
        "google: /v2/detect row missing language",
    );
}

#[tokio::test]
async fn google_http_status_categories_and_body_spans() {
    let harness = with_google().await;
    harness.provider.push(Reply::json(
        401,
        r#"{"error":{"message":"Unauthorized","status":"UNAUTHENTICATED"}}"#,
    ));
    let auth = harness
        .core
        .translate(&translate_input("hi"))
        .await
        .unwrap_err();
    assert_app_error(&auth, "authentication_failure", "google: Unauthorized");

    harness.provider.push(Reply::json(429, ""));
    let rate = harness
        .core
        .translate(&translate_input("hi"))
        .await
        .unwrap_err();
    assert_app_error(&rate, "rate_limited", "google: http 429");

    harness.provider.push(Reply::json(
        400,
        r#"{"error":{"message":"Language not supported","status":"INVALID_ARGUMENT"}}"#,
    ));
    let unsupported = harness
        .core
        .translate(&translate_input("hi"))
        .await
        .unwrap_err();
    assert_app_error(
        &unsupported,
        "unsupported_language",
        "google: Language not supported",
    );

    harness.provider.push(Reply::json(
        400,
        r#"{"error":{"message":"Quota exceeded. Check your project's quota.","status":"RESOURCE_EXHAUSTED"}}"#,
    ));
    let quota = harness
        .core
        .translate(&translate_input("hi"))
        .await
        .unwrap_err();
    assert_app_error(
        &quota,
        "quota_exceeded",
        "google: Quota exceeded. Check your project's quota.",
    );
}

#[tokio::test]
async fn service_account_token_failures_appear_on_the_translation_call() {
    let account = service_account_file();
    let credentials = account.credentials_path.clone();
    let harness = provider_harness(
        vec![],
        move |_| json!({ "google": core_support::google_service_account_slice(&credentials) }),
    )
    .await;
    let grant_error = || {
        Reply::json(
            400,
            r#"{"error":"invalid_grant","error_description":"Invalid JWT signature"}"#,
        )
    };
    harness.provider.push(grant_error());
    harness.provider.push(grant_error());
    let response = harness
        .core
        .provider_switch(&core_support::switch_request("google"))
        .await
        .unwrap();
    assert_eq!(
        response.error.as_deref(),
        Some(
            "google: failed to obtain access token \u{2014} invalid_grant: \
             Invalid JWT signature"
        )
    );
    let grant = harness
        .core
        .translate(&translate_input("hi"))
        .await
        .unwrap_err();
    assert_detail_error(
        &grant,
        "authentication_failure",
        "google: failed to obtain access token \u{2014} invalid_grant: Invalid JWT signature",
        "google: failed to obtain access token \u{2014} ",
        "invalid_grant: Invalid JWT signature",
    );

    let second_account = service_account_file();
    let second_credentials = second_account.credentials_path.clone();
    let second = provider_harness(vec![], move |_| {
        json!({ "google": core_support::google_service_account_slice(&second_credentials) })
    })
    .await;
    second.provider.push(Reply::json(200, "{}"));
    second.provider.push(Reply::json(200, "{}"));
    second
        .core
        .provider_switch(&core_support::switch_request("google"))
        .await
        .unwrap();
    let hollow = second
        .core
        .translate(&translate_input("hi"))
        .await
        .unwrap_err();
    assert_detail_error(
        &hollow,
        "authentication_failure",
        "google: failed to obtain access token \u{2014} Could not refresh access token.",
        "google: failed to obtain access token \u{2014} ",
        "Could not refresh access token.",
    );
}
