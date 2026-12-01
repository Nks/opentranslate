use super::mapper::libre_http_error;
use crate::error::{ErrorCategory, truncate_provider_detail};
use crate::http::MESSAGE_SEPARATOR;
use serde_json::{Value, json};

fn expect_http_error(status: u16, body: Option<&Value>, category: ErrorCategory, detail: &str) {
    let error = libre_http_error(status, body);
    assert_eq!(error.category(), category, "status {status}");
    assert_eq!(
        error.parts().message,
        format!("libretranslate: http {status} {MESSAGE_SEPARATOR} {detail}")
    );
}

#[test]
fn http_errors_map_detail_and_category_mapper_153() {
    expect_http_error(
        401,
        Some(&json!({ "error": "Invalid API key" })),
        ErrorCategory::AuthenticationFailure,
        "Invalid API key",
    );
    expect_http_error(429, None, ErrorCategory::RateLimited, "unknown");
    expect_http_error(
        503,
        Some(&Value::String("service down".to_owned())),
        ErrorCategory::EndpointUnreachable,
        "service down",
    );
    expect_http_error(
        400,
        Some(&json!("bad request")),
        ErrorCategory::InvalidProviderResponse,
        "bad request",
    );
}

#[test]
fn document_rejection_regex_beats_the_status_table_mapper_162() {
    for (status, detail) in [
        (400, "Invalid request: file format not supported"),
        (403, "Files translation are disabled on this server."),
        (400, "FILE FORMAT NOT SUPPORTED"),
    ] {
        expect_http_error(
            status,
            Some(&json!({ "error": detail })),
            ErrorCategory::UnsupportedDocumentType,
            detail,
        );
    }
    expect_http_error(
        403,
        Some(&json!({ "error": "Invalid API key" })),
        ErrorCategory::AuthenticationFailure,
        "Invalid API key",
    );
}

#[test]
fn oversized_details_truncate_to_200_units_mapper_158() {
    let long = "x".repeat(10_000);
    let body = json!({ "error": long });
    let error = libre_http_error(500, Some(&body));
    let truncated = truncate_provider_detail(&long).unwrap_or_default();
    assert!(truncated.ends_with('\u{2026}'));
    assert_eq!(
        error.parts().message,
        format!("libretranslate: http 500 {MESSAGE_SEPARATOR} {truncated}")
    );
    assert!(error.parts().message.chars().count() < 260);
    assert_eq!(error.parts().detail, None);
}

#[test]
fn unusable_error_bodies_fall_back_to_unknown_mapper_171() {
    for body in [
        json!(""),
        json!({ "error": "" }),
        json!({ "error": 7 }),
        json!(7),
        json!({ "detail": "other" }),
    ] {
        expect_http_error(
            500,
            Some(&body),
            ErrorCategory::EndpointUnreachable,
            "unknown",
        );
    }
}
