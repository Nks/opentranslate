use std::sync::Arc;
use std::time::Duration;

use crate::error::ErrorCategory;

use super::MESSAGE_SEPARATOR;
use super::gzip_fixtures::GZIP_ZEROS_4096;
use super::server::fake_server;
use super::server_script::ScriptedResponse;
use super::tests::{StaticAuth, assert_app_error, assert_cause_survives, kernel_for, test_mapper};

fn authed_kernel(
    server: &super::server::FakeServer,
    mapper: Arc<super::tests_error_mapping::CapturingMapper>,
) -> super::provider::ProviderHttp {
    let auth = Arc::new(StaticAuth {
        headers: vec![("x-auth".to_owned(), "secret".to_owned())],
    });
    kernel_for(server, Some(auth), mapper)
}

#[tokio::test]
async fn download_sends_accept_any_and_never_the_auth_header_provider_http() {
    let server = fake_server(vec![ScriptedResponse::status(200).bytes_body(b"filebytes")]).await;
    let kernel = authed_kernel(&server, test_mapper());
    let bytes = kernel
        .download(&server.url_for("/translated/file.bin"), 1024, None)
        .await
        .unwrap();
    assert_eq!(bytes, b"filebytes");
    let captured = &server.requests()[0];
    assert_eq!(captured.method, "GET");
    assert_eq!(captured.header("accept"), Some("*/*"));
    assert_eq!(captured.header("x-auth"), None);
}

#[tokio::test]
async fn cross_origin_download_is_refused_before_any_request_provider_http() {
    let server = fake_server(vec![]).await;
    let kernel = kernel_for(&server, None, test_mapper());
    let off_origin = server.base_url.replace("127.0.0.1", "localhost");
    let error = kernel
        .download(&format!("{off_origin}/f"), 1024, None)
        .await
        .unwrap_err();
    assert_app_error(
        &error,
        ErrorCategory::InvalidProviderResponse,
        "testprovider: download URL is not on the configured endpoint origin",
    );
    let wrong_scheme = server.base_url.replace("http://", "https://");
    kernel
        .download(&wrong_scheme, 1024, None)
        .await
        .unwrap_err();
    assert_eq!(server.request_count(), 0);
}

#[tokio::test]
async fn declared_content_length_over_cap_is_refused_provider_http() {
    let server = fake_server(vec![ScriptedResponse::status(200).text("abcde")]).await;
    let kernel = kernel_for(&server, None, test_mapper());
    let error = kernel
        .download(&server.url_for("/f"), 4, None)
        .await
        .unwrap_err();
    assert_app_error(
        &error,
        ErrorCategory::InvalidProviderResponse,
        "testprovider: downloaded file exceeds 4 bytes",
    );
}

#[tokio::test]
async fn declared_size_equal_to_cap_streams_fine_provider_http() {
    let server = fake_server(vec![ScriptedResponse::status(200).text("abcd")]).await;
    let kernel = kernel_for(&server, None, test_mapper());
    let bytes = kernel
        .download(&server.url_for("/f"), 4, None)
        .await
        .unwrap();
    assert_eq!(bytes, b"abcd");
}

#[tokio::test]
async fn missing_content_length_falls_to_the_streamed_cap_provider_http() {
    let server = fake_server(vec![ScriptedResponse::status(200).chunks(vec![
        vec![b'x'; 80],
        vec![b'x'; 80],
        vec![b'x'; 80],
        vec![b'x'; 80],
    ])])
    .await;
    let kernel = kernel_for(&server, None, test_mapper());
    let error = kernel
        .download(&server.url_for("/f"), 250, None)
        .await
        .unwrap_err();
    assert_app_error(
        &error,
        ErrorCategory::InvalidProviderResponse,
        "testprovider: downloaded file exceeds 250 bytes",
    );
}

#[tokio::test]
async fn download_cap_counts_decompressed_gzip_bytes_provider_http() {
    let over = fake_server(vec![
        ScriptedResponse::status(200)
            .bytes_body(GZIP_ZEROS_4096)
            .gzip_encoded(),
    ])
    .await;
    let kernel = kernel_for(&over, None, test_mapper());
    let error = kernel
        .download(&over.url_for("/f"), 1024, None)
        .await
        .unwrap_err();
    assert_app_error(
        &error,
        ErrorCategory::InvalidProviderResponse,
        "testprovider: downloaded file exceeds 1024 bytes",
    );
    let fits = fake_server(vec![
        ScriptedResponse::status(200)
            .bytes_body(GZIP_ZEROS_4096)
            .gzip_encoded(),
    ])
    .await;
    let kernel = kernel_for(&fits, None, test_mapper());
    let bytes = kernel
        .download(&fits.url_for("/f"), 8192, None)
        .await
        .unwrap();
    assert_eq!(bytes.len(), 4096);
}

#[tokio::test]
async fn download_non_ok_uses_the_error_mapper_provider_http() {
    let server = fake_server(vec![ScriptedResponse::status(500).json(r#"{"error":"x"}"#)]).await;
    let mapper = test_mapper();
    let kernel = kernel_for(&server, None, Arc::clone(&mapper));
    let error = kernel
        .download(&server.url_for("/f"), 1024, None)
        .await
        .unwrap_err();
    assert_eq!(error.message(), "mapped http 500");
    assert_eq!(
        mapper.seen(),
        Some((500, Some(serde_json::json!({"error": "x"}))))
    );
}

#[tokio::test]
async fn download_refuses_redirects_provider_http() {
    let server = fake_server(vec![
        ScriptedResponse::status(302).header("location", "http://elsewhere/f"),
    ])
    .await;
    let kernel = kernel_for(&server, None, test_mapper());
    let error = kernel
        .download(&server.url_for("/f"), 1024, None)
        .await
        .unwrap_err();
    assert_eq!(error.category(), ErrorCategory::EndpointUnreachable);
    assert!(
        error
            .message()
            .starts_with("testprovider: endpoint answered with a redirect (HTTP 302)")
    );
    assert_eq!(server.request_count(), 1);
}

#[tokio::test]
async fn truncated_content_length_download_reports_interrupted_provider_http() {
    let server = fake_server(vec![ScriptedResponse::raw_wire(
        b"HTTP/1.1 200 OK\r\ncontent-length: 64\r\nconnection: close\r\n\r\n01234567",
    )])
    .await;
    let kernel = kernel_for(&server, None, test_mapper());
    let error = kernel
        .download(&server.url_for("/f"), 1024, None)
        .await
        .unwrap_err();
    let app_text = format!("testprovider: download interrupted {MESSAGE_SEPARATOR} ");
    assert_app_error(&error, ErrorCategory::EndpointUnreachable, &app_text);
    assert_cause_survives(&error, &app_text);
}

#[tokio::test]
async fn download_stream_error_reports_interrupted_provider_http() {
    let server = fake_server(vec![
        ScriptedResponse::status(200)
            .chunks(vec![vec![b'a'; 64], vec![b'a'; 64]])
            .close_early(),
    ])
    .await;
    let kernel = kernel_for(&server, None, test_mapper());
    let error = kernel
        .download(&server.url_for("/f"), 1024, None)
        .await
        .unwrap_err();
    let app_text = format!("testprovider: download interrupted {MESSAGE_SEPARATOR} ");
    assert_app_error(&error, ErrorCategory::EndpointUnreachable, &app_text);
    assert_cause_survives(&error, &app_text);
}

#[tokio::test]
async fn download_honours_timeout_override_provider_http() {
    let server = fake_server(vec![
        ScriptedResponse::status(200)
            .bytes_body(b"late")
            .delay(Duration::from_secs(1)),
    ])
    .await;
    let kernel = kernel_for(&server, None, test_mapper());
    let error = kernel
        .download(
            &server.url_for("/f"),
            1024,
            Some(Duration::from_millis(100)),
        )
        .await
        .unwrap_err();
    assert_app_error(
        &error,
        ErrorCategory::EndpointUnreachable,
        &format!("testprovider: network error {MESSAGE_SEPARATOR} "),
    );
}
