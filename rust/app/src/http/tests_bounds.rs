use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;

use crate::error::ErrorCategory;

use super::MESSAGE_SEPARATOR;
use super::body::MAX_JSON_BODY_BYTES;
use super::gzip::gzip_stored;
use super::gzip_fixtures::GZIP_ZEROS_1048577;
use super::server::fake_server;
use super::server_script::ScriptedResponse;
use super::tests::{
    assert_app_error, get_request, kernel_for, kernel_for_with_timeout, test_mapper,
};

fn oversize_message() -> String {
    format!("testprovider: response body exceeds {MAX_JSON_BODY_BYTES} bytes")
}

fn invalid_json_message() -> String {
    "testprovider: response body is not valid JSON".to_owned()
}

#[tokio::test]
async fn json_body_over_the_cap_reports_oversize_response_body_46() {
    let body = format!("\"{}\"", "a".repeat(MAX_JSON_BODY_BYTES - 1));
    let server = fake_server(vec![
        ScriptedResponse::status(200).bytes_body(body.as_bytes()),
    ])
    .await;
    let kernel = kernel_for(&server, None, test_mapper());
    let error = kernel.execute(get_request("/a")).await.unwrap_err();
    assert_app_error(
        &error,
        ErrorCategory::InvalidProviderResponse,
        &oversize_message(),
    );
    assert_eq!(error.parts().message, oversize_message());
    assert_eq!(error.parts().detail, None);
}

#[tokio::test]
async fn json_body_exactly_at_the_cap_parses_response_body_46() {
    let body = format!("\"{}\"", "a".repeat(MAX_JSON_BODY_BYTES - 2));
    let server = fake_server(vec![
        ScriptedResponse::status(200).bytes_body(body.as_bytes()),
    ])
    .await;
    let kernel = kernel_for(&server, None, test_mapper());
    let value = kernel.execute(get_request("/a")).await.unwrap();
    assert_eq!(
        value.as_str().unwrap_or_default().len(),
        MAX_JSON_BODY_BYTES - 2
    );
}

#[tokio::test]
async fn json_cap_counts_decompressed_gzip_bytes_bounded_body_30() {
    let server = fake_server(vec![
        ScriptedResponse::status(200)
            .bytes_body(GZIP_ZEROS_1048577)
            .gzip_encoded(),
    ])
    .await;
    let kernel = kernel_for(&server, None, test_mapper());
    let error = kernel.execute(get_request("/a")).await.unwrap_err();
    assert_eq!(error.parts().message, oversize_message());
    assert_eq!(error.category(), ErrorCategory::InvalidProviderResponse);
}

#[tokio::test]
async fn gzip_body_is_decompressed_before_parse_response_body_33() {
    let payload = gzip_stored(br#"{"ok":true}"#);
    let server = fake_server(vec![
        ScriptedResponse::status(200)
            .bytes_body(&payload)
            .gzip_encoded(),
    ])
    .await;
    let kernel = kernel_for(&server, None, test_mapper());
    let value = kernel.execute(get_request("/a")).await.unwrap();
    assert_eq!(value, serde_json::json!({"ok": true}));
}

#[tokio::test]
async fn chunked_body_is_assembled_before_parse_bounded_body_43() {
    let server = fake_server(vec![
        ScriptedResponse::status(200).chunks(vec![b"{\"a\"".to_vec(), b":1}".to_vec()]),
    ])
    .await;
    let kernel = kernel_for(&server, None, test_mapper());
    let value = kernel.execute(get_request("/a")).await.unwrap();
    assert_eq!(value, serde_json::json!({"a": 1}));
}

#[tokio::test]
async fn empty_body_is_invalid_json_response_body_53() {
    let server = fake_server(vec![ScriptedResponse::status(200)]).await;
    let kernel = kernel_for(&server, None, test_mapper());
    let error = kernel.execute(get_request("/a")).await.unwrap_err();
    assert_eq!(error.parts().message, invalid_json_message());
    assert_eq!(error.category(), ErrorCategory::InvalidProviderResponse);
}

#[tokio::test]
async fn non_json_body_is_invalid_json_response_body_53() {
    let server = fake_server(vec![ScriptedResponse::status(200).text("not json")]).await;
    let kernel = kernel_for(&server, None, test_mapper());
    let error = kernel.execute(get_request("/a")).await.unwrap_err();
    assert_eq!(error.parts().message, invalid_json_message());
}

#[tokio::test]
async fn json_body_nested_deeper_than_the_parser_limit_is_invalid_json() {
    let body = format!("{}{}", "[".repeat(200), "]".repeat(200));
    let server = fake_server(vec![
        ScriptedResponse::status(200).bytes_body(body.as_bytes()),
    ])
    .await;
    let kernel = kernel_for(&server, None, test_mapper());
    let error = kernel.execute(get_request("/a")).await.unwrap_err();
    assert_eq!(error.parts().message, invalid_json_message());
    assert_eq!(error.category(), ErrorCategory::InvalidProviderResponse);
}

#[tokio::test]
async fn json_body_nested_within_the_parser_limit_parses() {
    let body = format!("{}{}", "[".repeat(100), "]".repeat(100));
    let server = fake_server(vec![
        ScriptedResponse::status(200).bytes_body(body.as_bytes()),
    ])
    .await;
    let kernel = kernel_for(&server, None, test_mapper());
    let value = kernel.execute(get_request("/a")).await.unwrap();
    assert_eq!(value.as_array().map(Vec::len), Some(1));
}

#[tokio::test]
async fn malformed_utf8_body_decodes_with_replacement_characters_response_body_11() {
    let server = fake_server(vec![
        ScriptedResponse::status(200).bytes_body(b"{\"a\":\"\xff\"}"),
    ])
    .await;
    let kernel = kernel_for(&server, None, test_mapper());
    let value = kernel.execute(get_request("/a")).await.unwrap();
    assert_eq!(value["a"], Value::String("\u{FFFD}".to_owned()));
}

#[tokio::test]
async fn per_request_timeout_override_reaches_the_transport_provider_http_161() {
    let server = fake_server(vec![
        ScriptedResponse::status(200)
            .json("{}")
            .delay(Duration::from_secs(1)),
    ])
    .await;
    let kernel = kernel_for(&server, None, test_mapper());
    let mut request = get_request("/a");
    request.timeout = Some(Duration::from_millis(100));
    let error = kernel.execute(request).await.unwrap_err();
    assert_app_error(
        &error,
        ErrorCategory::EndpointUnreachable,
        &format!("testprovider: network error {MESSAGE_SEPARATOR} "),
    );
}

#[tokio::test]
async fn config_default_timeout_applies_without_override_provider_http_161() {
    let server = fake_server(vec![
        ScriptedResponse::status(200)
            .json("{}")
            .delay(Duration::from_secs(1)),
    ])
    .await;
    let kernel = kernel_for_with_timeout(&server, Duration::from_millis(100), None, test_mapper());
    let error = kernel.execute(get_request("/a")).await.unwrap_err();
    assert_app_error(
        &error,
        ErrorCategory::EndpointUnreachable,
        &format!("testprovider: network error {MESSAGE_SEPARATOR} "),
    );
}

#[tokio::test]
async fn bom_prefixed_json_body_parses_response_body_11() {
    let server = fake_server(vec![
        ScriptedResponse::status(200).bytes_body(b"\xEF\xBB\xBF{\"ok\":true}"),
    ])
    .await;
    let kernel = kernel_for(&server, None, test_mapper());
    let value = kernel.execute(get_request("/a")).await.unwrap();
    assert_eq!(value, serde_json::json!({"ok": true}));
}

#[tokio::test]
async fn bom_prefixed_error_body_reaches_mapper_parsed_response_body_11() {
    let server = fake_server(vec![
        ScriptedResponse::status(500).bytes_body(b"\xEF\xBB\xBF{\"error\":\"boom\"}"),
    ])
    .await;
    let mapper = test_mapper();
    let kernel = kernel_for(&server, None, Arc::clone(&mapper));
    kernel.execute(get_request("/a")).await.unwrap_err();
    assert_eq!(
        mapper.seen(),
        Some((500, Some(serde_json::json!({"error": "boom"}))))
    );
}

#[tokio::test]
async fn timeout_covers_body_reads_after_headers_core_crates_a4() {
    let server = fake_server(vec![
        ScriptedResponse::status(200)
            .chunks(vec![b"{\"a\"".to_vec(), b":1}".to_vec()])
            .part_delay(Duration::from_secs(1)),
    ])
    .await;
    let kernel = kernel_for_with_timeout(&server, Duration::from_millis(200), None, test_mapper());
    let error = kernel.execute(get_request("/a")).await.unwrap_err();
    assert_app_error(
        &error,
        ErrorCategory::EndpointUnreachable,
        &format!("testprovider: response interrupted {MESSAGE_SEPARATOR} "),
    );
    assert!(error.parts().detail.is_some());
}

#[tokio::test]
async fn body_closed_mid_stream_reports_interrupted_response_body_38() {
    let server = fake_server(vec![
        ScriptedResponse::status(200)
            .chunks(vec![b"{\"a\"".to_vec(), b":1}".to_vec()])
            .close_early(),
    ])
    .await;
    let kernel = kernel_for(&server, None, test_mapper());
    let error = kernel.execute(get_request("/a")).await.unwrap_err();
    assert_app_error(
        &error,
        ErrorCategory::EndpointUnreachable,
        &format!("testprovider: response interrupted {MESSAGE_SEPARATOR} "),
    );
    assert!(error.parts().detail.is_some());
}
