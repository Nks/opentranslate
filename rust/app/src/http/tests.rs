use std::sync::Arc;
use std::time::Duration;

use crate::error::{CoreError, ErrorCategory};

use super::provider::{
    AuthHeaders, BoxFuture, ExecuteRequest, HttpMethod, ProviderHttp, ProviderHttpConfig,
    RequestBody, document_request_timeout, strip_trailing_slash,
};
use super::server::{FakeServer, fake_server};
use super::server_script::ScriptedResponse;
use super::tests_error_mapping::{CapturingMapper, app_error_text};

pub(crate) struct StaticAuth {
    pub(crate) headers: Vec<(String, String)>,
}

impl AuthHeaders for StaticAuth {
    fn request_headers(&self) -> BoxFuture<'_, Result<Vec<(String, String)>, CoreError>> {
        let headers = self.headers.clone();
        Box::pin(async move { Ok(headers) })
    }
}

struct FailingAuth;

impl AuthHeaders for FailingAuth {
    fn request_headers(&self) -> BoxFuture<'_, Result<Vec<(String, String)>, CoreError>> {
        Box::pin(async {
            Err(app_error_text(
                ErrorCategory::AuthenticationFailure,
                "auth boom",
            ))
        })
    }
}

pub(crate) fn test_mapper() -> Arc<CapturingMapper> {
    Arc::new(CapturingMapper::default())
}

pub(crate) fn kernel_for(
    server: &FakeServer,
    auth: Option<Arc<dyn AuthHeaders>>,
    mapper: Arc<CapturingMapper>,
) -> ProviderHttp {
    ProviderHttp::new(ProviderHttpConfig {
        provider_id: "testprovider".to_owned(),
        base_url: server.base_url.clone(),
        timeout: Duration::from_secs(5),
        accept_invalid_certificates: false,
        auth,
        error_mapper: mapper,
    })
    .unwrap()
}

pub(crate) fn kernel_for_with_timeout(
    server: &FakeServer,
    timeout: Duration,
    auth: Option<Arc<dyn AuthHeaders>>,
    mapper: Arc<CapturingMapper>,
) -> ProviderHttp {
    ProviderHttp::new(ProviderHttpConfig {
        provider_id: "testprovider".to_owned(),
        base_url: server.base_url.clone(),
        timeout,
        accept_invalid_certificates: false,
        auth,
        error_mapper: mapper,
    })
    .unwrap()
}

pub(crate) fn get_request(path: &str) -> ExecuteRequest<'_> {
    ExecuteRequest {
        method: HttpMethod::Get,
        path,
        body: None,
        extra_headers: Vec::new(),
        accept: None,
        timeout: None,
    }
}

pub(crate) fn post_request(path: &str, body: RequestBody) -> ExecuteRequest<'_> {
    ExecuteRequest {
        method: HttpMethod::Post,
        path,
        body: Some(body),
        extra_headers: Vec::new(),
        accept: None,
        timeout: None,
    }
}

pub(crate) fn assert_app_error(error: &CoreError, category: ErrorCategory, app_text: &str) {
    assert_eq!(error.category(), category);
    assert!(
        error.message().starts_with(app_text),
        "message {:?} must start with {app_text:?}",
        error.message()
    );
}

pub(crate) fn assert_cause_survives(error: &CoreError, app_text: &str) {
    assert!(
        error
            .message()
            .strip_prefix(app_text)
            .is_some_and(|cause| !cause.is_empty()),
        "the underlying cause must survive in the message: {}",
        error.message()
    );
}

#[tokio::test]
async fn execute_resolves_parsed_json_on_2xx_kernel() {
    let server = fake_server(vec![ScriptedResponse::status(200).json(r#"{"ok":true}"#)]).await;
    let kernel = kernel_for(&server, None, test_mapper());
    let value = kernel.execute(get_request("/translate")).await.unwrap();
    assert_eq!(value, serde_json::json!({"ok": true}));
}

#[tokio::test]
async fn execute_concatenates_base_url_and_path_without_normalization_kernel() {
    let server = fake_server(vec![ScriptedResponse::status(200).json("{}")]).await;
    let kernel = kernel_for(&server, None, test_mapper());
    kernel
        .execute(get_request("/language/translate/v2?q=x"))
        .await
        .unwrap();
    let requests = server.requests();
    assert_eq!(requests[0].path, "/language/translate/v2?q=x");
    assert_eq!(requests[0].method, "GET");
}

#[tokio::test]
async fn execute_sends_accept_json_by_default_and_override_kernel() {
    let server = fake_server(vec![
        ScriptedResponse::status(200).json("{}"),
        ScriptedResponse::status(200).json("{}"),
    ])
    .await;
    let kernel = kernel_for(&server, None, test_mapper());
    kernel.execute(get_request("/a")).await.unwrap();
    let mut request = get_request("/b");
    request.accept = Some("text/plain");
    kernel.execute(request).await.unwrap();
    let requests = server.requests();
    assert_eq!(requests[0].header("accept"), Some("application/json"));
    assert_eq!(requests[1].header("accept"), Some("text/plain"));
}

#[tokio::test]
async fn execute_sends_extra_headers_kernel() {
    let server = fake_server(vec![ScriptedResponse::status(200).json("{}")]).await;
    let kernel = kernel_for(&server, None, test_mapper());
    let mut request = get_request("/a");
    request.extra_headers = vec![("x-trace".to_owned(), "abc".to_owned())];
    kernel.execute(request).await.unwrap();
    assert_eq!(server.requests()[0].header("x-trace"), Some("abc"));
}

#[tokio::test]
async fn execute_attaches_auth_header_last_so_it_wins_provider_http() {
    let server = fake_server(vec![ScriptedResponse::status(200).json("{}")]).await;
    let auth = Arc::new(StaticAuth {
        headers: vec![("x-auth".to_owned(), "secret".to_owned())],
    });
    let kernel = kernel_for(&server, Some(auth), test_mapper());
    let mut request = get_request("/a");
    request.extra_headers = vec![("x-auth".to_owned(), "stale".to_owned())];
    kernel.execute(request).await.unwrap();
    assert_eq!(server.requests()[0].header("x-auth"), Some("secret"));
}

#[tokio::test]
async fn auth_failure_propagates_untouched_without_transport_wrap_provider_http() {
    let server = fake_server(vec![]).await;
    let kernel = kernel_for(&server, Some(Arc::new(FailingAuth)), test_mapper());
    let error = kernel.execute(get_request("/a")).await.unwrap_err();
    assert_eq!(error.category(), ErrorCategory::AuthenticationFailure);
    assert_eq!(error.message(), "auth boom");
    assert_eq!(server.request_count(), 0);
}

#[tokio::test]
async fn post_form_body_sets_urlencoded_content_type_and_wire_shape_kernel() {
    let server = fake_server(vec![ScriptedResponse::status(200).json("{}")]).await;
    let kernel = kernel_for(&server, None, test_mapper());
    let body = RequestBody::Form(vec![
        ("q".to_owned(), "hello world".to_owned()),
        ("plus+space".to_owned(), "a b".to_owned()),
    ]);
    kernel
        .execute(post_request("/translate", body))
        .await
        .unwrap();
    let captured = &server.requests()[0];
    assert_eq!(captured.method, "POST");
    assert_eq!(
        captured.header("content-type"),
        Some("application/x-www-form-urlencoded")
    );
    assert_eq!(captured.body_text(), "q=hello+world&plus%2Bspace=a+b");
}

#[tokio::test]
async fn form_body_keeps_a_caller_content_type_above_the_plain_default() {
    let server = fake_server(vec![ScriptedResponse::status(200).json("{}")]).await;
    let kernel = kernel_for(&server, None, test_mapper());
    let mut request = post_request(
        "/token",
        RequestBody::Form(vec![("grant_type".to_owned(), "jwt-bearer".to_owned())]),
    );
    request.extra_headers = vec![(
        "content-type".to_owned(),
        "application/x-www-form-urlencoded;charset=UTF-8".to_owned(),
    )];
    kernel.execute(request).await.unwrap();
    let captured = &server.requests()[0];
    assert_eq!(
        captured.header("content-type"),
        Some("application/x-www-form-urlencoded;charset=UTF-8")
    );
    assert_eq!(captured.body_text(), "grant_type=jwt-bearer");
}

#[tokio::test]
async fn form_body_percent_encodes_every_other_byte_like_urlsearchparams_tostring() {
    let server = fake_server(vec![ScriptedResponse::status(200).json("{}")]).await;
    let kernel = kernel_for(&server, None, test_mapper());
    let body = RequestBody::Form(vec![
        ("aA1*-._".to_owned(), "!~'()".to_owned()),
        ("sp ace".to_owned(), "é".to_owned()),
    ]);
    kernel
        .execute(post_request("/translate", body))
        .await
        .unwrap();
    assert_eq!(
        server.requests()[0].body_text(),
        "aA1*-._=%21%7E%27%28%29&sp+ace=%C3%A9"
    );
}

#[tokio::test]
async fn multipart_body_streams_without_forced_content_type_kernel() {
    let server = fake_server(vec![ScriptedResponse::status(200).json("{}")]).await;
    let kernel = kernel_for(&server, None, test_mapper());
    let form = reqwest::multipart::Form::new().text("q", "hello");
    kernel
        .execute(post_request(
            "/translate_file",
            RequestBody::Multipart(form),
        ))
        .await
        .unwrap();
    let captured = &server.requests()[0];
    let content_type = captured.header("content-type").unwrap_or_default();
    assert!(content_type.starts_with("multipart/form-data; boundary="));
    assert!(captured.body_text().contains("name=\"q\""));
}

#[test]
fn strip_trailing_slash_provider_http() {
    assert_eq!(
        strip_trailing_slash("http://host:1234/"),
        "http://host:1234"
    );
    assert_eq!(strip_trailing_slash("http://host:1234"), "http://host:1234");
    assert_eq!(strip_trailing_slash("http://host//"), "http://host/");
    assert_eq!(strip_trailing_slash("/"), "");
}

#[test]
fn document_timeout_is_max_of_request_timeout_and_five_minutes_limits() {
    assert_eq!(
        document_request_timeout(Duration::from_secs(15)),
        Duration::from_secs(300)
    );
    assert_eq!(
        document_request_timeout(Duration::from_secs(600)),
        Duration::from_secs(600)
    );
}

#[tokio::test]
async fn accept_invalid_certificates_builds_a_working_client_for_both_values() {
    for accept_invalid_certificates in [false, true] {
        let server = fake_server(vec![ScriptedResponse::status(200).json("{}")]).await;
        let kernel = ProviderHttp::new(ProviderHttpConfig {
            provider_id: "testprovider".to_owned(),
            base_url: server.base_url.clone(),
            timeout: Duration::from_secs(5),
            accept_invalid_certificates,
            auth: None,
            error_mapper: test_mapper(),
        })
        .unwrap();
        kernel.execute(get_request("/a")).await.unwrap();
        assert_eq!(server.request_count(), 1);
    }
}
