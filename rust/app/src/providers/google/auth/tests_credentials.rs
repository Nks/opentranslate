use serde_json::{Value, json};

use crate::error::ErrorCategory;
use crate::http::server::fake_server;

use super::FAILED_TOKEN_APP_TEXT;
use super::case_support::{assert_token_failure, failed_token_message, file_case};
use super::service_account::{
    MISSING_CLIENT_EMAIL, MISSING_PRIVATE_KEY, NOT_A_SERVICE_ACCOUNT_OBJECT, NOT_VALID_JSON,
};
use super::test_support::{CLIENT_EMAIL, build_client};

#[tokio::test]
async fn missing_credentials_file_fails_before_any_request() {
    let server = fake_server(Vec::new()).await;
    let dir = tempfile::tempdir().expect("temp dir");
    let missing = dir.path().join("absent-service-account.json");
    let client = build_client(
        server.url_for("/token"),
        missing.to_str().expect("utf-8 path").to_owned(),
    );
    let error = client.token().await.expect_err("no credentials");
    assert_eq!(error.category(), ErrorCategory::AuthenticationFailure);
    assert!(error.message().starts_with(FAILED_TOKEN_APP_TEXT));
    assert!(error.message().contains("absent-service-account.json"));
    assert_eq!(server.request_count(), 0);
}

#[tokio::test]
async fn invalid_json_credentials_files_say_the_file_is_not_valid_json() {
    for file_text in ["this file is not json", "", "{", "["] {
        let case = file_case(file_text).await;
        let error = failed_token_message(&case).await;
        assert_eq!(error.category(), ErrorCategory::AuthenticationFailure);
        assert!(
            error
                .message()
                .strip_prefix(FAILED_TOKEN_APP_TEXT)
                .is_some_and(|cause| cause.starts_with(NOT_VALID_JSON)),
            "case {file_text:?}: {}",
            error.message()
        );
        assert_eq!(case.server.request_count(), 0);
    }
}

#[tokio::test]
async fn non_object_credentials_roots_are_rejected() {
    let echo_marker = "ROOT-STRING-7d1e";
    for file_text in [
        "null",
        "[]",
        "5",
        "true",
        &format!("\"{echo_marker} PEM-looking content\""),
        r#"["auth-positional@test.example","-----BEGIN PRIVATE KEY-----"]"#,
    ] {
        let case = file_case(file_text).await;
        let error = failed_token_message(&case).await;
        assert_token_failure(&error, NOT_A_SERVICE_ACCOUNT_OBJECT);
        assert!(!error.message().contains(echo_marker));
        assert_eq!(case.server.request_count(), 0);
    }
}

#[tokio::test]
async fn credentials_missing_required_fields_name_the_field() {
    let without_email =
        json!({ "private_key": "-----BEGIN PRIVATE KEY-----\nAAAA\n-----END PRIVATE KEY-----" });
    let without_key = json!({ "client_email": CLIENT_EMAIL });
    let empty_email = json!({ "client_email": "", "private_key": "-----BEGIN PRIVATE KEY-----\nAAAA\n-----END PRIVATE KEY-----" });
    for (value, expected) in [
        (&without_email, MISSING_CLIENT_EMAIL),
        (&without_key, MISSING_PRIVATE_KEY),
        (&empty_email, MISSING_CLIENT_EMAIL),
    ] {
        let case = file_case(&value.to_string()).await;
        let error = failed_token_message(&case).await;
        assert_token_failure(&error, expected);
        assert_eq!(case.server.request_count(), 0);
    }
}

#[tokio::test]
async fn wrong_type_required_fields_are_reported_as_a_shape_error() {
    let valid_key = "-----BEGIN PRIVATE KEY-----\nAAAA\n-----END PRIVATE KEY-----";
    let cases = [
        json!({ "client_email": 5, "private_key": valid_key }),
        json!({ "client_email": CLIENT_EMAIL, "private_key": true }),
        json!({ "client_email": ["a"], "private_key": valid_key }),
    ];
    for value in &cases {
        let case = file_case(&value.to_string()).await;
        let error = failed_token_message(&case).await;
        assert_token_failure(&error, NOT_A_SERVICE_ACCOUNT_OBJECT);
        assert_eq!(case.server.request_count(), 0);
    }
}

#[tokio::test]
async fn unparsable_private_key_never_echoes_key_material() {
    let broken_pem = "-----BEGIN PRIVATE KEY-----\nbm90LWEta2V5LWF0LWFsbCBub3QtYS1rZXktYXQtYWxs\n-----END PRIVATE KEY-----\n";
    let value: Value = json!({ "client_email": CLIENT_EMAIL, "private_key": broken_pem });
    let case = file_case(&value.to_string()).await;
    let error = failed_token_message(&case).await;
    assert_eq!(error.category(), ErrorCategory::AuthenticationFailure);
    assert!(error.message().starts_with(FAILED_TOKEN_APP_TEXT));
    assert!(
        error
            .message()
            .strip_prefix(FAILED_TOKEN_APP_TEXT)
            .is_some_and(|cause| !cause.is_empty()),
        "the key parse failure must survive in the message: {}",
        error.message()
    );
    assert!(!error.message().contains("PRIVATE"));
    assert!(!error.message().contains("BEGIN"));
    assert!(!error.message().contains("bm90LWEta2V5"));
    assert_eq!(case.server.request_count(), 0);
}
