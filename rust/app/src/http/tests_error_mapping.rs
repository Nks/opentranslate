use std::io::Error as IoError;
use std::io::ErrorKind;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::Value;

use crate::error::{CoreError, ErrorCategory};

use super::provider::{ProviderErrorMapper, ProviderHttp, ProviderHttpConfig};
use super::server::fake_server;
use super::server_script::ScriptedResponse;
use super::tests::{assert_app_error, assert_cause_survives, get_request, kernel_for, test_mapper};
use super::transport::category_for_transport_error;
use super::{MESSAGE_SEPARATOR, app_message_error};

#[derive(Default)]
pub(crate) struct CapturingMapper {
    seen: Mutex<Option<(u16, Option<Value>)>>,
}

impl CapturingMapper {
    pub(crate) fn seen(&self) -> Option<(u16, Option<Value>)> {
        self.seen.lock().unwrap().clone()
    }
}

impl ProviderErrorMapper for CapturingMapper {
    fn map_error(&self, status: u16, body: Option<Value>) -> CoreError {
        *self.seen.lock().unwrap() = Some((status, body));
        app_error_text(
            ErrorCategory::InvalidProviderResponse,
            &format!("mapped http {status}"),
        )
    }
}

pub(crate) fn app_error_text(category: ErrorCategory, message: &str) -> CoreError {
    app_message_error(category, message)
}

fn redirect_message(status: u16) -> String {
    format!(
        "testprovider: endpoint answered with a redirect (HTTP {status}) {MESSAGE_SEPARATOR} \
         Redirects are not followed; use the final URL as the endpoint in Settings."
    )
}

#[tokio::test]
async fn every_3xx_status_is_refused_without_following_provider_http() {
    for status in [301_u16, 302, 303, 307, 308] {
        let server = fake_server(vec![ScriptedResponse::status(status)]).await;
        let kernel = kernel_for(&server, None, test_mapper());
        let error = kernel.execute(get_request("/a")).await.unwrap_err();
        assert_app_error(
            &error,
            ErrorCategory::EndpointUnreachable,
            &redirect_message(status),
        );
        assert_eq!(error.message(), redirect_message(status));
        assert_eq!(server.request_count(), 1);
    }
}

#[tokio::test]
async fn non_ok_reads_parsed_json_body_then_calls_error_mapper_provider_http() {
    let server = fake_server(vec![
        ScriptedResponse::status(500).json(r#"{"error":"boom"}"#),
    ])
    .await;
    let mapper = test_mapper();
    let kernel = kernel_for(&server, None, Arc::clone(&mapper));
    let error = kernel.execute(get_request("/a")).await.unwrap_err();
    assert_eq!(error.message(), "mapped http 500");
    assert_eq!(
        mapper.seen(),
        Some((500, Some(serde_json::json!({"error": "boom"}))))
    );
}

#[tokio::test]
async fn error_mapper_gets_text_when_error_body_is_not_json_provider_http() {
    let server = fake_server(vec![ScriptedResponse::status(400).text("bad request")]).await;
    let mapper = test_mapper();
    let kernel = kernel_for(&server, None, Arc::clone(&mapper));
    kernel.execute(get_request("/a")).await.unwrap_err();
    assert_eq!(
        mapper.seen(),
        Some((400, Some(Value::String("bad request".to_owned()))))
    );
}

#[tokio::test]
async fn an_overly_deep_error_body_reaches_mapper_as_plain_text() {
    let deep = format!("{}{}", "[".repeat(130), "]".repeat(130));
    let server = fake_server(vec![ScriptedResponse::status(500).text(&deep)]).await;
    let mapper = test_mapper();
    let kernel = kernel_for(&server, None, Arc::clone(&mapper));
    kernel.execute(get_request("/a")).await.unwrap_err();
    assert_eq!(mapper.seen(), Some((500, Some(Value::String(deep)))));
}

#[tokio::test]
async fn oversized_error_body_reaches_mapper_as_null_bounds() {
    let huge = "x".repeat(64 * 1024 + 1);
    let server = fake_server(vec![ScriptedResponse::status(503).text(&huge)]).await;
    let mapper = test_mapper();
    let kernel = kernel_for(&server, None, Arc::clone(&mapper));
    kernel.execute(get_request("/a")).await.unwrap_err();
    assert_eq!(mapper.seen(), Some((503, None)));
}

#[tokio::test]
async fn error_body_at_the_cap_still_reaches_mapper_bounds() {
    let at_cap = "x".repeat(64 * 1024);
    let server = fake_server(vec![ScriptedResponse::status(503).text(&at_cap)]).await;
    let mapper = test_mapper();
    let kernel = kernel_for(&server, None, Arc::clone(&mapper));
    kernel.execute(get_request("/a")).await.unwrap_err();
    let seen = mapper
        .seen()
        .unwrap_or_else(|| panic!("mapper never called"));
    assert_eq!(seen.0, 503);
    assert_eq!(seen.1, Some(Value::String("x".repeat(64 * 1024))),);
}

#[tokio::test]
async fn parsed_json_null_error_body_reaches_mapper_as_null_response_body() {
    let server = fake_server(vec![ScriptedResponse::status(422).json("null")]).await;
    let mapper = test_mapper();
    let kernel = kernel_for(&server, None, Arc::clone(&mapper));
    kernel.execute(get_request("/a")).await.unwrap_err();
    assert_eq!(mapper.seen(), Some((422, None)));
}

#[tokio::test]
async fn interrupted_error_body_reaches_mapper_as_null_response_body() {
    let server = fake_server(vec![
        ScriptedResponse::status(500)
            .chunks(vec![b"{\"a\"".to_vec(), b":1}".to_vec()])
            .close_early(),
    ])
    .await;
    let mapper = test_mapper();
    let kernel = kernel_for(&server, None, Arc::clone(&mapper));
    kernel.execute(get_request("/a")).await.unwrap_err();
    assert_eq!(mapper.seen(), Some((500, None)));
}

#[tokio::test]
async fn execute_or_null_returns_null_on_404_without_mapper_provider_http() {
    let server = fake_server(vec![ScriptedResponse::status(404).text("not json at all")]).await;
    let mapper = test_mapper();
    let kernel = kernel_for(&server, None, Arc::clone(&mapper));
    let value = kernel
        .execute_or_null(get_request("/frontend/settings"))
        .await
        .unwrap();
    assert_eq!(value, None);
    assert_eq!(mapper.seen(), None);
    assert_eq!(server.request_count(), 1);
}

#[tokio::test]
async fn execute_or_null_maps_errors_for_other_statuses_provider_http() {
    let server = fake_server(vec![ScriptedResponse::status(403).json("{}")]).await;
    let mapper = test_mapper();
    let kernel = kernel_for(&server, None, Arc::clone(&mapper));
    let error = kernel
        .execute_or_null(get_request("/frontend/settings"))
        .await
        .unwrap_err();
    assert_eq!(error.message(), "mapped http 403");
    assert_eq!(mapper.seen(), Some((403, Some(serde_json::json!({})))));
}

#[test]
fn send_classifies_certificate_failures_as_tls_error() {
    let certificate = rustls::Error::InvalidCertificate(rustls::CertificateError::UnknownIssuer);
    assert_eq!(
        category_for_transport_error(&certificate),
        ErrorCategory::TlsError
    );
}

#[test]
fn send_classifies_other_transport_failures_as_endpoint_unreachable() {
    assert_eq!(
        category_for_transport_error(&IoError::new(ErrorKind::ConnectionRefused, "refused")),
        ErrorCategory::EndpointUnreachable
    );
    assert_eq!(
        category_for_transport_error(&IoError::other("anything else")),
        ErrorCategory::EndpointUnreachable
    );
}

#[tokio::test]
async fn invalid_header_name_fails_as_network_error_without_sending_provider_http() {
    let server = fake_server(vec![]).await;
    let kernel = kernel_for(&server, None, test_mapper());
    let mut request = get_request("/a");
    request.extra_headers = vec![("bad header".to_owned(), "x".to_owned())];
    let error = kernel.execute(request).await.unwrap_err();
    assert_app_error(
        &error,
        ErrorCategory::EndpointUnreachable,
        &format!("testprovider: network error {MESSAGE_SEPARATOR} "),
    );
    assert_eq!(server.request_count(), 0);
}

#[tokio::test]
async fn invalid_header_value_fails_as_network_error_without_sending_provider_http() {
    let server = fake_server(vec![]).await;
    let kernel = kernel_for(&server, None, test_mapper());
    let mut request = get_request("/a");
    request.extra_headers = vec![("x-trace".to_owned(), "two\nlines".to_owned())];
    let error = kernel.execute(request).await.unwrap_err();
    assert_app_error(
        &error,
        ErrorCategory::EndpointUnreachable,
        &format!("testprovider: network error {MESSAGE_SEPARATOR} "),
    );
    assert_eq!(server.request_count(), 0);
}

#[tokio::test]
async fn refused_connection_is_endpoint_unreachable() {
    let error_mapper: Arc<dyn ProviderErrorMapper> = test_mapper();
    let kernel = ProviderHttp::new(ProviderHttpConfig {
        provider_id: "testprovider".to_owned(),
        base_url: "http://127.0.0.1:1".to_owned(),
        timeout: Duration::from_secs(5),
        accept_invalid_certificates: false,
        auth: None,
        error_mapper,
    })
    .unwrap();
    let error = kernel.execute(get_request("/a")).await.unwrap_err();
    let app_text = format!("testprovider: network error {MESSAGE_SEPARATOR} ");
    assert_app_error(&error, ErrorCategory::EndpointUnreachable, &app_text);
    assert_cause_survives(&error, &app_text);
}

#[tokio::test]
async fn transport_failure_wraps_with_network_error_text_provider_http() {
    let server = fake_server(vec![]).await;
    let base_url = server.base_url.clone();
    server.closed().await;
    let mapper = test_mapper();
    let error_mapper: Arc<dyn ProviderErrorMapper> = mapper.clone();
    let kernel = ProviderHttp::new(ProviderHttpConfig {
        provider_id: "testprovider".to_owned(),
        base_url,
        timeout: Duration::from_secs(1),
        accept_invalid_certificates: false,
        auth: None,
        error_mapper,
    })
    .unwrap();
    let error = kernel.execute(get_request("/a")).await.unwrap_err();
    let app_text = format!("testprovider: network error {MESSAGE_SEPARATOR} ");
    assert_app_error(&error, ErrorCategory::EndpointUnreachable, &app_text);
    assert_cause_survives(&error, &app_text);
    assert_eq!(mapper.seen(), None);
}
