use serde_json::json;

use crate::error::{CoreError, ErrorCategory, truncate_provider_detail};

use super::mapper::google_http_error;

fn expect_invalid(error: &CoreError, message: &str) {
    assert_eq!(error.category(), ErrorCategory::InvalidProviderResponse);
    assert_eq!(error.error_name(), "AppError");
    assert_eq!(error.parts().message, message);
}

#[test]
fn http_error_detail_comes_from_the_body_or_the_status_mapper_145() {
    let with_message = google_http_error(
        429,
        Some(&json!({"error": {"message": "Too Many Requests"}})),
    );
    assert_eq!(
        with_message.parts().message,
        "google: Too Many Requests",
        "detail text reaches the message"
    );
    assert_eq!(with_message.category(), ErrorCategory::RateLimited);
    expect_invalid(
        &google_http_error(400, Some(&json!("plain"))),
        "google: http 400",
    );
    expect_invalid(
        &google_http_error(
            400,
            Some(&json!({"error": {"message": "", "status": "OMITTED"}})),
        ),
        "google: http 400",
    );
    assert_eq!(
        google_http_error(503, None).parts().message,
        "google: http 503"
    );
}

#[test]
fn status_table_drives_categories_without_a_400_body_mapper_500() {
    for (status, category) in [
        (401_u16, ErrorCategory::AuthenticationFailure),
        (403, ErrorCategory::AuthenticationFailure),
        (402, ErrorCategory::QuotaExceeded),
        (429, ErrorCategory::RateLimited),
        (404, ErrorCategory::EndpointUnreachable),
        (500, ErrorCategory::EndpointUnreachable),
        (503, ErrorCategory::EndpointUnreachable),
        (418, ErrorCategory::InvalidProviderResponse),
    ] {
        let error = google_http_error(status, None);
        assert_eq!(error.category(), category, "status {status}");
        assert_eq!(
            error.parts().message,
            format!("google: http {status}"),
            "status {status}"
        );
    }
}

#[test]
fn four_hundred_disambiguation_runs_only_for_400_mapper_152() {
    let language_body = json!({
        "error": { "status": "INVALID_ARGUMENT", "message": "Language code xx is not supported" }
    });
    assert_eq!(
        google_http_error(400, Some(&language_body)).category(),
        ErrorCategory::UnsupportedLanguage
    );
    assert_eq!(
        google_http_error(403, Some(&language_body)).category(),
        ErrorCategory::AuthenticationFailure,
        "trap 21: a 403 keeps the status-table category"
    );
    for (status_name, category) in [
        ("PERMISSION_DENIED", ErrorCategory::AuthenticationFailure),
        ("UNAUTHENTICATED", ErrorCategory::AuthenticationFailure),
        ("RESOURCE_EXHAUSTED", ErrorCategory::QuotaExceeded),
    ] {
        let error = google_http_error(
            400,
            Some(&json!({"error": { "status": status_name, "message": "denied" }})),
        );
        assert_eq!(error.category(), category, "status {status_name}");
    }
    let unrelated = google_http_error(
        400,
        Some(&json!({"error": { "status": "INVALID_ARGUMENT", "message": "bad q" }})),
    );
    expect_invalid(&unrelated, "google: bad q");
}

#[test]
fn unsupported_language_needles_match_like_the_regex_mapper_166() {
    for message in [
        "Language 'xx' is not supported",
        "Locale not supported",
        "the LOCALE is bad",
        "feature NOT   supported here",
        "not\tSUPPORTED",
    ] {
        let error = google_http_error(
            400,
            Some(&json!({"error": { "status": "INVALID_ARGUMENT", "message": message }})),
        );
        assert_eq!(
            error.category(),
            ErrorCategory::UnsupportedLanguage,
            "message: {message}"
        );
    }
    for message in ["notsupported", "note supported", "no spacesupported"] {
        let error = google_http_error(
            400,
            Some(&json!({"error": { "status": "INVALID_ARGUMENT", "message": message }})),
        );
        assert_eq!(
            error.category(),
            ErrorCategory::InvalidProviderResponse,
            "message: {message}"
        );
    }
}

#[test]
fn provider_detail_truncates_at_200_chars_mapper_490() {
    let long = "x".repeat(201);
    let error = google_http_error(429, Some(&json!({"error": {"message": long}})));
    let expected = truncate_provider_detail(&long).unwrap_or_default();
    assert_eq!(error.parts().message, format!("google: {expected}"));
    assert_eq!(expected.chars().count(), 201);
    assert!(expected.ends_with('\u{2026}'));
    let parts = error.parts();
    assert_eq!(parts.app_text, parts.message);
    assert_eq!(parts.detail, None);
}
