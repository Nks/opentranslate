use serde_json::json;

use crate::error::{CoreError, ErrorCategory};
use crate::http::server::{FakeServer, fake_server};
use crate::http::server_script::ScriptedResponse;

use super::FAILED_TOKEN_APP_TEXT;
use super::test_support::{
    CLIENT_EMAIL, TestClient, build_client, test_key, write_credentials_json,
    write_credentials_text,
};

pub(crate) struct ErrorCase {
    pub(crate) server: FakeServer,
    pub(crate) client: TestClient,
    _dir: tempfile::TempDir,
}

pub(crate) async fn response_case(responses: Vec<ScriptedResponse>) -> ErrorCase {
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

pub(crate) async fn file_case(file_text: &str) -> ErrorCase {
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

pub(crate) async fn failed_token_message(case: &ErrorCase) -> CoreError {
    case.client.token().await.expect_err("token failure")
}

pub(crate) fn assert_wrapped_failure(error: &CoreError, category: ErrorCategory, inner: &str) {
    assert_eq!(error.category(), category);
    assert_eq!(error.error_name(), "AppError");
    assert_eq!(error.parts().app_text, FAILED_TOKEN_APP_TEXT);
    assert_eq!(error.parts().detail.as_deref(), Some(inner));
    assert_eq!(
        error.parts().message,
        format!("{FAILED_TOKEN_APP_TEXT}{inner}")
    );
}

pub(crate) fn assert_token_failure(error: &CoreError, inner: &str) {
    assert_wrapped_failure(error, ErrorCategory::AuthenticationFailure, inner);
}
