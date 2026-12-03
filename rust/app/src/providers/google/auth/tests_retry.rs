use std::time::Duration;

use crate::error::ErrorCategory;
use crate::http::server::fake_server;

use super::FAILED_TOKEN_APP_TEXT;
use super::NETWORK_ERROR_APP_TEXT;
use super::test_support::{
    build_client, build_client_with_timeout, fixture, status_json, status_text, test_key,
    token_json, write_credentials,
};
use super::token_request::is_retryable_status;

#[tokio::test]
async fn retryable_status_classes_reach_the_full_retry_budget() {
    for (status, category) in [
        (408_u16, ErrorCategory::EndpointUnreachable),
        (429, ErrorCategory::RateLimited),
        (500, ErrorCategory::EndpointUnreachable),
        (503, ErrorCategory::EndpointUnreachable),
    ] {
        let responses = vec![
            status_json(
                status,
                r#"{"error":"server_error","error_description":"transient"}"#
            );
            4
        ];
        let case = fixture(responses).await;
        let error = case.client.token().await.expect_err("retry budget spent");
        assert_eq!(error.category(), category);
        assert_eq!(
            error.parts().message,
            format!("{FAILED_TOKEN_APP_TEXT}server_error: transient")
        );
        assert_eq!(error.parts().app_text, FAILED_TOKEN_APP_TEXT);
        assert_eq!(case.server.request_count(), 4);
        assert_eq!(
            case.client.sleeper.delays_taken(),
            [
                Duration::from_millis(100),
                Duration::from_millis(500),
                Duration::from_millis(1500)
            ]
        );
    }
}

#[tokio::test]
async fn client_status_errors_never_retry_the_token_post() {
    for status in [400_u16, 401, 403] {
        let case = fixture(vec![status_json(
            status,
            r#"{"error":"invalid_grant","error_description":"assertion malformed"}"#,
        )])
        .await;
        let error = case.client.token().await.expect_err("client error");
        assert_eq!(error.category(), ErrorCategory::AuthenticationFailure);
        assert_eq!(
            error.parts().message,
            format!("{FAILED_TOKEN_APP_TEXT}invalid_grant: assertion malformed")
        );
        assert_eq!(case.server.request_count(), 1);
        assert_eq!(case.client.sleeper.delays_taken(), [] as [Duration; 0]);
    }
}

#[tokio::test]
async fn token_flow_recovers_after_one_transient_server_error() {
    let case = fixture(vec![status_text(503, "busy"), token_json("recovered")]).await;
    assert_eq!(case.client.token().await.expect("token"), "recovered");
    assert_eq!(case.server.request_count(), 2);
    assert_eq!(
        case.client.sleeper.delays_taken(),
        [Duration::from_millis(100)]
    );
}

#[tokio::test]
async fn transport_failure_retries_twice_and_keeps_the_unreachable_category() {
    let port = {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("free port");
        listener.local_addr().expect("local addr").port()
    };
    let key = test_key();
    let dir = tempfile::tempdir().expect("temp dir");
    let path = write_credentials(dir.path(), &key);
    let client = build_client(format!("http://127.0.0.1:{port}/token"), path);

    let error = client.token().await.expect_err("connect refused");
    assert_eq!(error.category(), ErrorCategory::EndpointUnreachable);
    assert_eq!(error.parts().app_text, FAILED_TOKEN_APP_TEXT);
    assert!(error.parts().detail.is_some());
    assert!(
        error
            .parts()
            .message
            .starts_with(&format!("{FAILED_TOKEN_APP_TEXT}{NETWORK_ERROR_APP_TEXT}"))
    );
    assert_eq!(
        client.sleeper.delays_taken(),
        [Duration::from_millis(100), Duration::from_millis(500)]
    );
}

#[tokio::test]
async fn slow_token_endpoint_stops_at_the_request_timeout() {
    let server = fake_server(vec![
        status_text(200, "late").delay(Duration::from_secs(10)),
        status_text(200, "late").delay(Duration::from_secs(10)),
        status_text(200, "late").delay(Duration::from_secs(10)),
    ])
    .await;
    let key = test_key();
    let dir = tempfile::tempdir().expect("temp dir");
    let path = write_credentials(dir.path(), &key);
    let client =
        build_client_with_timeout(server.url_for("/token"), path, Duration::from_millis(100));

    let error = client.token().await.expect_err("token request timed out");
    assert_eq!(error.category(), ErrorCategory::EndpointUnreachable);
    assert_eq!(error.parts().app_text, FAILED_TOKEN_APP_TEXT);
    assert!(
        error
            .parts()
            .message
            .starts_with(&format!("{FAILED_TOKEN_APP_TEXT}{NETWORK_ERROR_APP_TEXT}")),
        "unexpected text: {error:?}"
    );
    assert_eq!(server.request_count(), 3);
    assert_eq!(
        client.sleeper.delays_taken(),
        [Duration::from_millis(100), Duration::from_millis(500)]
    );
}

#[test]
fn only_408_429_and_server_error_statuses_are_retryable() {
    for status in [408_u16, 429, 500, 599] {
        assert!(is_retryable_status(status), "{status} must retry");
    }
    for status in [
        1, 99, 100, 102, 199, 200, 204, 301, 399, 400, 401, 402, 403, 404, 409, 499,
    ] {
        assert!(!is_retryable_status(status), "{status} must not retry");
    }
}
