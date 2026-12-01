use std::time::Duration;

use crate::error::{CoreError, ErrorCategory};

use super::MESSAGE_SEPARATOR;
use super::provider::{ProviderHttp, ProviderHttpConfig};
use super::server::fake_server;
use super::server_script::ScriptedResponse;
use super::tests::{
    assert_app_error, get_request, kernel_for, kernel_for_with_timeout, test_mapper,
};

const API_KEY_QUERY: &str = "key=SENTINEL-SECRET-123";
const API_KEY_SENTINEL: &str = "SENTINEL-SECRET-123";

fn assert_free_of_query_key(error: &CoreError) {
    let detail = error.parts().detail.as_deref().unwrap_or_default();
    let texts = [
        error.parts().message.as_str(),
        error.parts().app_text.as_str(),
        detail,
    ];
    for text in texts {
        assert!(
            !text.contains(API_KEY_SENTINEL),
            "{text:?} leaks the api key"
        );
        assert!(
            !text.contains("key="),
            "{text:?} leaks the key query parameter"
        );
    }
}

fn closed_server_kernel(base_url: String) -> ProviderHttp {
    ProviderHttp::new(ProviderHttpConfig {
        provider_id: "testprovider".to_owned(),
        base_url,
        timeout: Duration::from_secs(1),
        accept_invalid_certificates: false,
        auth: None,
        error_mapper: test_mapper(),
    })
    .unwrap()
}

#[tokio::test]
async fn connect_failure_error_text_omits_query_key_google_http_client_54() {
    let server = fake_server(vec![]).await;
    let base_url = server.base_url.clone();
    server.closed().await;
    let kernel = closed_server_kernel(base_url);
    let error = kernel
        .execute(get_request(&format!("/a?{API_KEY_QUERY}")))
        .await
        .unwrap_err();
    assert_app_error(
        &error,
        ErrorCategory::EndpointUnreachable,
        &format!("testprovider: network error {MESSAGE_SEPARATOR} "),
    );
    assert_free_of_query_key(&error);
}

#[tokio::test]
async fn timeout_error_text_omits_query_key_google_http_client_54() {
    let server = fake_server(vec![
        ScriptedResponse::status(200)
            .json("{}")
            .delay(Duration::from_secs(1)),
    ])
    .await;
    let kernel = kernel_for_with_timeout(&server, Duration::from_millis(100), None, test_mapper());
    let error = kernel
        .execute(get_request(&format!("/a?{API_KEY_QUERY}")))
        .await
        .unwrap_err();
    assert_app_error(
        &error,
        ErrorCategory::EndpointUnreachable,
        &format!("testprovider: network error {MESSAGE_SEPARATOR} "),
    );
    assert_free_of_query_key(&error);
}

#[tokio::test]
async fn interrupted_body_error_text_omits_query_key_google_http_client_54() {
    let server = fake_server(vec![
        ScriptedResponse::status(200)
            .chunks(vec![b"{\"a\"".to_vec(), b":1}".to_vec()])
            .close_early(),
    ])
    .await;
    let kernel = kernel_for(&server, None, test_mapper());
    let error = kernel
        .execute(get_request(&format!("/a?{API_KEY_QUERY}")))
        .await
        .unwrap_err();
    assert_app_error(
        &error,
        ErrorCategory::EndpointUnreachable,
        &format!("testprovider: response interrupted {MESSAGE_SEPARATOR} "),
    );
    assert_free_of_query_key(&error);
}

#[tokio::test]
async fn interrupted_download_error_text_omits_query_key_google_http_client_54() {
    let server = fake_server(vec![
        ScriptedResponse::status(200)
            .chunks(vec![vec![b'a'; 64], vec![b'a'; 64]])
            .close_early(),
    ])
    .await;
    let kernel = kernel_for(&server, None, test_mapper());
    let error = kernel
        .download(&server.url_for(&format!("/f?{API_KEY_QUERY}")), 1024, None)
        .await
        .unwrap_err();
    assert_app_error(
        &error,
        ErrorCategory::EndpointUnreachable,
        &format!("testprovider: download interrupted {MESSAGE_SEPARATOR} "),
    );
    assert_free_of_query_key(&error);
}
