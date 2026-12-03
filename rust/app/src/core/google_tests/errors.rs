use crate::http::server_script::ScriptedResponse;

use super::{assert_app_error, google_core};

#[tokio::test]
async fn a_google_languages_body_without_data_fails_the_switch() {
    let harness = google_core(vec![ScriptedResponse::status(200).json("{}")]).await;
    let response = harness.switch_google().await;
    assert_eq!(
        response.error.as_deref(),
        Some("google: /v2/languages response missing data.languages")
    );
    assert!(response.languages.is_empty());
    assert_eq!(harness.server.request_count(), 1);
}

#[tokio::test]
async fn google_names_that_are_blank_fail_language_normalization() {
    let harness = google_core(vec![
        ScriptedResponse::status(200)
            .json(r#"{"data":{"languages":[{"language":"en","name":" "}]}}"#),
    ])
    .await;
    let response = harness.switch_google().await;
    assert_eq!(
        response.error.as_deref(),
        Some("normalizeLanguage: name must be non-empty")
    );
}

#[tokio::test]
async fn google_missing_data_rows_come_back_verbatim() {
    let harness = google_core(vec![]).await;
    harness.switch_google_ok().await;
    let hollow = harness
        .translate_error(ScriptedResponse::status(200).json("{}"))
        .await;
    assert_app_error(
        &hollow,
        "invalid_provider_response",
        "google: /v2 response missing data.translations",
    );
    let empty_rows = harness
        .translate_error(ScriptedResponse::status(200).json(r#"{"data":{"translations":[]}}"#))
        .await;
    assert_app_error(
        &empty_rows,
        "invalid_provider_response",
        "google: /v2 response missing data.translations",
    );
    let no_text = harness
        .translate_error(ScriptedResponse::status(200).json(r#"{"data":{"translations":[{}]}}"#))
        .await;
    assert_app_error(
        &no_text,
        "invalid_provider_response",
        "google: /v2 translation entry missing translatedText",
    );
    let no_detections = harness
        .detect_error(ScriptedResponse::status(200).json("{}"))
        .await;
    assert_app_error(
        &no_detections,
        "invalid_provider_response",
        "google: /v2/detect response missing detections",
    );
    let empty_row = harness
        .detect_error(ScriptedResponse::status(200).json(r#"{"data":{"detections":[[]]}}"#))
        .await;
    assert_app_error(
        &empty_row,
        "invalid_provider_response",
        "google: /v2/detect row empty",
    );
    let no_language = harness
        .detect_error(
            ScriptedResponse::status(200).json(r#"{"data":{"detections":[[{"confidence":0.5}]]}}"#),
        )
        .await;
    assert_app_error(
        &no_language,
        "invalid_provider_response",
        "google: /v2/detect row missing language",
    );
}

#[tokio::test]
async fn google_http_status_categories_and_body_spans() {
    let harness = google_core(vec![]).await;
    harness.switch_google_ok().await;
    let auth = harness
        .translate_error(
            ScriptedResponse::status(401)
                .json(r#"{"error":{"message":"Unauthorized","status":"UNAUTHENTICATED"}}"#),
        )
        .await;
    assert_app_error(&auth, "authentication_failure", "google: Unauthorized");

    let rate = harness.translate_error(ScriptedResponse::status(429)).await;
    assert_app_error(&rate, "rate_limited", "google: http 429");

    let unsupported =
        harness
            .translate_error(ScriptedResponse::status(400).json(
                r#"{"error":{"message":"Language not supported","status":"INVALID_ARGUMENT"}}"#,
            ))
            .await;
    assert_app_error(
        &unsupported,
        "unsupported_language",
        "google: Language not supported",
    );

    let quota = harness
        .translate_error(ScriptedResponse::status(400).json(
            r#"{"error":{"message":"Quota exceeded. Check your project's quota.","status":"RESOURCE_EXHAUSTED"}}"#,
        ))
        .await;
    assert_app_error(
        &quota,
        "quota_exceeded",
        "google: Quota exceeded. Check your project's quota.",
    );
}
