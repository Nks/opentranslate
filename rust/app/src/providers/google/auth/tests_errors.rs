use std::time::Duration;

use serde_json::json;

use crate::error::ErrorCategory;

use super::COULD_NOT_REFRESH_MESSAGE;
use super::FAILED_TOKEN_APP_TEXT;
use super::case_support::{
    assert_token_failure, assert_wrapped_failure, failed_token_message, response_case,
};
use super::test_support::{body_json, fixture, status_json, status_text};

#[test]
fn failed_token_template_keeps_its_wording() {
    assert_eq!(
        FAILED_TOKEN_APP_TEXT,
        "google: failed to obtain access token \u{2014} "
    );
}

#[tokio::test]
async fn composed_error_body_text_reaches_the_wrap() {
    let case = response_case(vec![status_json(
        400,
        r#"{"error":"invalid_grant","error_description":"Invalid grant: account not found"}"#,
    )])
    .await;
    let error = failed_token_message(&case).await;
    assert_token_failure(&error, "invalid_grant: Invalid grant: account not found");
    assert_eq!(case.server.request_count(), 1);
    assert_eq!(case.client.sleeper.delays_taken(), [] as [Duration; 0]);
}

#[tokio::test]
async fn error_body_without_description_composes_the_error_code() {
    let case = response_case(vec![status_json(401, r#"{"error":"unauthorized_client"}"#)]).await;
    let error = failed_token_message(&case).await;
    assert_token_failure(&error, "unauthorized_client");
    assert_eq!(case.server.request_count(), 1);
}

#[tokio::test]
async fn empty_error_fields_fall_back_to_the_http_status() {
    for body in [
        r#"{"error":"","error_description":"kept"}"#,
        r#"{"error":null,"error_description":"kept"}"#,
        r#"{"error":null,"error_description":null}"#,
    ] {
        let case = response_case(vec![status_json(403, body)]).await;
        let error = failed_token_message(&case).await;
        assert_token_failure(&error, "google: token endpoint returned HTTP status 403");
        assert_eq!(case.server.request_count(), 1);
    }
}

#[tokio::test]
async fn non_string_error_fields_fall_back_to_the_http_status() {
    for body in [
        r#"{"error":{"code":403,"message":"denied"}}"#,
        r#"{"error":401,"error_description":null}"#,
        r#"{"error":true}"#,
        r#"{"error":{"error_description":"nested"},"error_description":"outer"}"#,
    ] {
        let case = response_case(vec![status_json(403, body)]).await;
        let error = failed_token_message(&case).await;
        assert_token_failure(&error, "google: token endpoint returned HTTP status 403");
        assert!(!error.parts().message.contains("undefined"));
        assert!(!error.parts().message.contains("object"));
    }
}

#[tokio::test]
async fn non_string_error_description_keeps_the_error_code() {
    for body in [
        r#"{"error":"invalid_grant","error_description":{"json":"blob"}}"#,
        r#"{"error":"invalid_grant","error_description":42}"#,
        r#"{"error":"invalid_grant","error_description":["dropped"]}"#,
        r#"{"error":"invalid_grant","error_description":true}"#,
    ] {
        let case = response_case(vec![status_json(400, body)]).await;
        let error = failed_token_message(&case).await;
        assert_token_failure(&error, "invalid_grant");
        assert_eq!(case.server.request_count(), 1);
    }
}

#[tokio::test]
async fn server_error_text_is_cut_to_200_characters() {
    let long_error = "e".repeat(500);
    let long_description = "d".repeat(500);
    let case = response_case(vec![status_json(
        400,
        &json!({ "error": long_error, "error_description": long_description }).to_string(),
    )])
    .await;
    let error = failed_token_message(&case).await;
    assert_token_failure(&error, &format!("{}: {}", "e".repeat(200), "d".repeat(200)));
}

#[tokio::test]
async fn array_error_fields_are_not_rendered_into_errors() {
    for body in [
        r#"{"error":["invalid_grant","assertion_expired"]}"#,
        r#"{"error":[["a","b"],4,null],"error_description":[{},[]]}"#,
        r#"{"error":[],"error_description":[null,true]}"#,
        r#"[{"error":"invalid_grant","error_description":"inner"}]"#,
    ] {
        let case = response_case(vec![status_json(403, body)]).await;
        let error = failed_token_message(&case).await;
        assert_token_failure(&error, "google: token endpoint returned HTTP status 403");
        assert_eq!(case.server.request_count(), 1);
    }
}

#[tokio::test]
async fn error_bodies_without_an_error_field_report_the_http_status() {
    for (status, body_response) in [
        (400_u16, status_text(400, "not json at all")),
        (
            401_u16,
            status_json(401, r#"{"error_description":"orphan"}"#),
        ),
        (403_u16, status_json(403, "[]")),
    ] {
        let case = response_case(vec![body_response]).await;
        let error = failed_token_message(&case).await;
        assert_token_failure(
            &error,
            &format!("google: token endpoint returned HTTP status {status}"),
        );
        assert_eq!(case.server.request_count(), 1);
    }
}

#[tokio::test]
async fn non_authentication_statuses_carry_their_own_categories() {
    for (status, category) in [
        (404_u16, ErrorCategory::EndpointUnreachable),
        (402, ErrorCategory::QuotaExceeded),
        (409, ErrorCategory::InvalidProviderResponse),
    ] {
        let case = response_case(vec![status_json(
            status,
            r#"{"error_description":"orphan"}"#,
        )])
        .await;
        let error = failed_token_message(&case).await;
        assert_wrapped_failure(
            &error,
            category,
            &format!("google: token endpoint returned HTTP status {status}"),
        );
        assert_eq!(case.server.request_count(), 1);
    }
}

#[tokio::test]
async fn success_without_access_token_reports_could_not_refresh() {
    for body in ["{}", r#"{"access_token":""}"#, r#"{"token_type":"Bearer"}"#] {
        let case = response_case(vec![body_json(body)]).await;
        let error = failed_token_message(&case).await;
        assert_wrapped_failure(
            &error,
            ErrorCategory::InvalidProviderResponse,
            COULD_NOT_REFRESH_MESSAGE,
        );
        assert_eq!(case.server.request_count(), 1);
        assert_eq!(case.client.sleeper.delays_taken(), [] as [Duration; 0]);
    }
}

#[tokio::test]
async fn unreadable_success_body_reports_invalid_provider_response() {
    let case = response_case(vec![status_text(200, "plain text")]).await;
    let error = failed_token_message(&case).await;
    assert_wrapped_failure(
        &error,
        ErrorCategory::InvalidProviderResponse,
        "google: response body is not valid JSON",
    );
    assert_eq!(case.server.request_count(), 1);
}

#[tokio::test]
async fn malformed_token_response_bodies_are_rejected() {
    for body in [
        r#"{"access_token":"no-life"}"#,
        r#"{"access_token":"","expires_in":3600}"#,
        r#"{"access_token":"string-life","expires_in":"3600"}"#,
        r#"{"access_token":"soon-life","expires_in":"soon"}"#,
        r#"{"access_token":"flag-life","expires_in":true}"#,
        r#"{"access_token":"null-life","expires_in":null}"#,
        r#"{"access_token":"neg-life","expires_in":-5}"#,
        r#"[{"access_token":"array-life","expires_in":3600}]"#,
    ] {
        let case = fixture(vec![body_json(body)]).await;
        let error = case.client.token().await.expect_err("malformed body");
        assert_eq!(error.category(), ErrorCategory::InvalidProviderResponse);
        assert_eq!(
            error.parts().message,
            format!("{FAILED_TOKEN_APP_TEXT}{COULD_NOT_REFRESH_MESSAGE}")
        );
        assert_eq!(case.server.request_count(), 1);
        assert_eq!(case.client.sleeper.delays_taken(), [] as [Duration; 0]);
    }
}

#[tokio::test]
async fn malformed_token_response_never_echoes_the_response_body() {
    let marker = "BODY-MARKER-3f6c";
    let case = fixture(vec![body_json(&format!(
        "{{\"access_token\":\"{marker}\",\"expires_in\":\"{marker}\"}}"
    ))])
    .await;
    let error = case.client.token().await.expect_err("malformed body");
    assert!(!error.parts().message.contains(marker));
    assert!(
        !error
            .parts()
            .detail
            .as_deref()
            .is_some_and(|detail| detail.contains(marker))
    );
}

#[tokio::test]
async fn zero_expires_in_caches_a_token_that_is_due_again_at_once() {
    let case = fixture(vec![
        body_json(r#"{"access_token":"zero-life","expires_in":0}"#),
        body_json(r#"{"access_token":"zero-life-again","expires_in":0}"#),
    ])
    .await;
    assert_eq!(case.client.token().await.expect("first"), "zero-life");
    assert_eq!(
        case.client.token().await.expect("second"),
        "zero-life-again"
    );
    assert_eq!(case.server.request_count(), 2);
    assert_eq!(case.client.sleeper.delays_taken(), [] as [Duration; 0]);
}

#[tokio::test]
async fn expiry_far_in_the_future_is_capped_at_24_hours() {
    let case = fixture(vec![
        body_json(r#"{"access_token":"long-life","expires_in":999999999}"#),
        body_json(r#"{"access_token":"long-life-again","expires_in":999999999}"#),
    ])
    .await;
    assert_eq!(case.client.token().await.expect("first"), "long-life");
    case.client.clock.advance(86_099_999);
    assert_eq!(case.client.token().await.expect("cached"), "long-life");
    case.client.clock.advance(1);
    assert_eq!(
        case.client.token().await.expect("refreshed"),
        "long-life-again"
    );
    assert_eq!(case.server.request_count(), 2);
}
