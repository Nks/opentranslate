use std::time::Duration;

use serde_json::{Value, json};

use crate::error::{CoreError, ErrorCategory};
use crate::http::server::{FakeServer, fake_server};
use crate::http::server_script::ScriptedResponse;

use super::service_account::{MISSING_CLIENT_EMAIL, MISSING_PRIVATE_KEY, NOT_A_CREDENTIAL_OBJECT};
use super::test_support::{
    CLIENT_EMAIL, TestClient, body_json, build_client, status_json, status_text, test_key,
    write_credentials_json, write_credentials_text,
};
use super::{COULD_NOT_REFRESH_MESSAGE, FAILED_TOKEN_APP_TEXT};

struct ErrorCase {
    server: FakeServer,
    client: TestClient,
    _dir: tempfile::TempDir,
}

async fn response_case(responses: Vec<ScriptedResponse>) -> ErrorCase {
    let key = test_key();
    let server = fake_server(responses).await;
    let dir = tempfile::tempdir().expect("temp dir");
    let path = write_credentials_json(
        dir.path(),
        &json!({ "client_email": CLIENT_EMAIL, "private_key": key.private_pem }),
    );
    let client = build_client(server.url_for("/token"), path);
    ErrorCase {
        server,
        client,
        _dir: dir,
    }
}

async fn file_case(file_text: &str) -> ErrorCase {
    let server = fake_server(Vec::new()).await;
    let dir = tempfile::tempdir().expect("temp dir");
    let path = write_credentials_text(dir.path(), file_text);
    let client = build_client(server.url_for("/token"), path);
    ErrorCase {
        server,
        client,
        _dir: dir,
    }
}

fn assert_token_failure(error: &CoreError, inner: &str) {
    assert_eq!(error.category(), ErrorCategory::AuthenticationFailure);
    assert_eq!(error.error_name(), "AppError");
    assert_eq!(error.parts().app_text, FAILED_TOKEN_APP_TEXT);
    assert_eq!(error.parts().detail.as_deref(), Some(inner));
    assert_eq!(
        error.parts().message,
        format!("{FAILED_TOKEN_APP_TEXT}{inner}")
    );
}

async fn failed_token_message(case: &ErrorCase) -> CoreError {
    case.client.token().await.expect_err("token failure")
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
async fn error_body_without_description_composes_undefined() {
    let case = response_case(vec![status_json(401, r#"{"error":"unauthorized_client"}"#)]).await;
    let error = failed_token_message(&case).await;
    assert_token_failure(&error, "unauthorized_client: undefined");
    assert_eq!(case.server.request_count(), 1);
}

#[tokio::test]
async fn non_string_error_fields_render_like_a_template_literal() {
    for (body, inner) in [
        (
            r#"{"error":{"code":403,"message":"denied"}}"#,
            "[object Object]: undefined",
        ),
        (r#"{"error":401,"error_description":null}"#, "401: null"),
        (r#"{"error":true}"#, "true: undefined"),
    ] {
        let case = response_case(vec![status_json(403, body)]).await;
        let error = failed_token_message(&case).await;
        assert_token_failure(&error, inner);
    }
}

#[tokio::test]
async fn array_error_fields_join_with_commas_like_a_template_literal() {
    for (body, inner) in [
        (
            r#"{"error":["invalid_grant","assertion_expired"]}"#,
            "invalid_grant,assertion_expired: undefined",
        ),
        (
            r#"{"error":[["a","b"],4,null],"error_description":[{},[]]}"#,
            "a,b,4,null: [object Object],",
        ),
        (
            r#"{"error":[],"error_description":[null,true]}"#,
            ": null,true",
        ),
    ] {
        let case = response_case(vec![status_json(403, body)]).await;
        let error = failed_token_message(&case).await;
        assert_token_failure(&error, inner);
        assert_eq!(case.server.request_count(), 1);
    }
}

#[tokio::test]
async fn error_bodies_without_an_error_field_fall_back_to_the_status_line() {
    for (status, body_response) in [
        (
            404_u16,
            status_json(404, r#"{"error_description":"orphan"}"#),
        ),
        (400, status_text(400, "not json at all")),
        (403, status_json(403, "[]")),
    ] {
        let case = response_case(vec![body_response]).await;
        let error = failed_token_message(&case).await;
        assert_token_failure(&error, &format!("Request failed with status code {status}"));
        assert_eq!(case.server.request_count(), 1);
    }
}

#[tokio::test]
async fn success_without_access_token_reports_the_library_refresh_failure() {
    for body in ["{}", r#"{"access_token":""}"#, r#"{"token_type":"Bearer"}"#] {
        let case = response_case(vec![body_json(body)]).await;
        let error = failed_token_message(&case).await;
        assert_token_failure(&error, COULD_NOT_REFRESH_MESSAGE);
        assert_eq!(case.server.request_count(), 1);
        assert_eq!(case.client.sleeper.delays_taken(), [] as [Duration; 0]);
    }
}

#[tokio::test]
async fn unreadable_success_body_is_reported_as_a_token_failure() {
    let case = response_case(vec![status_text(200, "plain text")]).await;
    let error = failed_token_message(&case).await;
    assert_token_failure(&error, "google: response body is not valid JSON");
    assert_eq!(case.server.request_count(), 1);
}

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
    assert_eq!(error.parts().app_text, FAILED_TOKEN_APP_TEXT);
    assert!(
        error
            .parts()
            .message
            .contains("absent-service-account.json")
    );
    assert_eq!(server.request_count(), 0);
}

#[tokio::test]
async fn unparsable_credentials_file_wraps_the_parse_error() {
    let case = file_case("this file is not json").await;
    let error = failed_token_message(&case).await;
    assert_eq!(error.category(), ErrorCategory::AuthenticationFailure);
    assert_eq!(error.parts().app_text, FAILED_TOKEN_APP_TEXT);
    assert!(error.parts().detail.is_some());
    assert_eq!(case.server.request_count(), 0);
}

#[tokio::test]
async fn falsy_credentials_root_reports_the_library_shape_error() {
    let case = file_case("null").await;
    let error = failed_token_message(&case).await;
    assert_token_failure(&error, NOT_A_CREDENTIAL_OBJECT);
    assert_eq!(case.server.request_count(), 0);
}

#[tokio::test]
async fn credentials_missing_required_fields_use_the_library_messages() {
    let without_email =
        json!({ "private_key": "-----BEGIN PRIVATE KEY-----\nAAAA\n-----END PRIVATE KEY-----" });
    let without_key = json!({ "client_email": CLIENT_EMAIL });
    let numeric_email = json!({ "client_email": 5, "private_key": "-----BEGIN PRIVATE KEY-----\nAAAA\n-----END PRIVATE KEY-----" });
    for (value, expected) in [
        (&without_email, MISSING_CLIENT_EMAIL),
        (&without_key, MISSING_PRIVATE_KEY),
        (&numeric_email, MISSING_CLIENT_EMAIL),
    ] {
        let case = file_case(&value.to_string()).await;
        let error = failed_token_message(&case).await;
        assert_token_failure(&error, expected);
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
    assert_eq!(error.parts().app_text, FAILED_TOKEN_APP_TEXT);
    assert!(error.parts().detail.is_some());
    assert!(!error.parts().message.contains("PRIVATE"));
    assert!(!error.parts().message.contains("BEGIN"));
    assert!(!error.parts().message.contains("bm90LWEta2V5"));
    assert_eq!(case.server.request_count(), 0);
}
