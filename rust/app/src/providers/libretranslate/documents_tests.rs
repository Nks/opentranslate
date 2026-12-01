use serde_json::json;

use super::MAX_DOCUMENT_DOWNLOAD_BYTES;
use super::test_support::{build_adapter, document_input, libre_settings, request_paths};
use crate::error::{CoreError, ErrorCategory};
use crate::http::MESSAGE_SEPARATOR;
use crate::http::server::{FakeServer, fake_server};
use crate::http::server_script::ScriptedResponse;
use crate::providers::contract::DocumentTranslationOutput;
use crate::types::translation::SourceLanguageSelection;

const DOWNLOAD_PATH: &str = "/download_file/uuid.report.pdf";
const API_KEY: &str = "SENSITIVE-FIXTURE-6f1c2a7e";
const TRANSLATED_BYTES: [u8; 6] = [0x25, 0x50, 0x44, 0x46, 0x00, 0xff];

fn upload_ok(url: &str) -> ScriptedResponse {
    ScriptedResponse::status(200).json(&json!({ "translatedFileUrl": url }).to_string())
}

async fn document_output(
    server: &FakeServer,
    source: SourceLanguageSelection,
    secret: Option<&'static str>,
) -> Result<DocumentTranslationOutput, CoreError> {
    let (adapter, _reads) = build_adapter(libre_settings(&server.base_url), secret);
    adapter.translate_document(document_input(source)).await
}

fn field_position(body: &[u8], field: &str) -> usize {
    let needle = format!("name=\"{field}\"").into_bytes();
    body.windows(needle.len())
        .position(|window| window == needle)
        .unwrap_or_else(|| panic!("multipart body has no {field} field"))
}

fn part_headers(body: &[u8], field: &str) -> String {
    let text = String::from_utf8_lossy(body).into_owned();
    let at = text.find(&format!("name=\"{field}\"")).unwrap();
    let block = &text[at..];
    block[..block.find("\r\n\r\n").unwrap()].to_owned()
}

#[tokio::test]
async fn upload_is_multipart_and_download_bytes_are_verbatim_ipc_555() {
    let server = fake_server(vec![]).await;
    server.push_response(upload_ok(&server.url_for(DOWNLOAD_PATH)));
    server.push_response(ScriptedResponse::status(200).bytes_body(&TRANSLATED_BYTES));
    let output = document_output(&server, SourceLanguageSelection::Auto, None)
        .await
        .unwrap();
    assert_eq!(output.content, TRANSLATED_BYTES);
    assert_eq!(output.provider, "libretranslate");
    let requests = server.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].method, "POST");
    assert_eq!(requests[0].path, "/translate_file");
    let upload_body = &requests[0].body;
    let content_type = requests[0].header("content-type").unwrap_or("");
    assert!(content_type.starts_with("multipart/form-data; boundary="));
    assert!(
        String::from_utf8_lossy(upload_body).contains("filename=\"report.pdf\""),
        "upload keeps the file name"
    );
    assert!(
        part_headers(upload_body, "file").contains("Content-Type: application/octet-stream"),
        "the file part carries the octet-stream type that undici sends"
    );
    assert!(upload_body.windows(4).any(|window| window == [1, 2, 3, 4]));
    assert!(
        field_position(upload_body, "file") < field_position(upload_body, "source")
            && field_position(upload_body, "source") < field_position(upload_body, "target")
    );
    let upload_text = String::from_utf8_lossy(upload_body).into_owned();
    let source_at = field_position(upload_body, "source");
    assert!(upload_text[source_at..].starts_with("name=\"source\"\r\n\r\nauto\r\n"));
    assert!(!upload_text.contains("api_key"));
    assert_eq!(requests[1].method, "GET");
    assert_eq!(requests[1].path, DOWNLOAD_PATH);
}

#[tokio::test]
async fn explicit_source_code_reaches_the_upload_form_ipc_555() {
    let server = fake_server(vec![]).await;
    server.push_response(upload_ok(&server.url_for(DOWNLOAD_PATH)));
    server.push_response(ScriptedResponse::status(200).bytes_body(&TRANSLATED_BYTES));
    document_output(
        &server,
        SourceLanguageSelection::Explicit {
            code: "de".to_owned(),
        },
        None,
    )
    .await
    .unwrap();
    let upload_body = server.requests()[0].body_text();
    let source_at = field_position(upload_body.as_bytes(), "source");
    assert!(upload_body[source_at..].starts_with("name=\"source\"\r\n\r\nde\r\n"));
}

#[tokio::test]
async fn upload_appends_the_api_key_last_and_the_download_stays_clean_ipc_567() {
    let server = fake_server(vec![]).await;
    server.push_response(upload_ok(&server.url_for(DOWNLOAD_PATH)));
    server.push_response(ScriptedResponse::status(200).bytes_body(&TRANSLATED_BYTES));
    document_output(&server, SourceLanguageSelection::Auto, Some(API_KEY))
        .await
        .unwrap();
    let requests = server.requests();
    let upload_body = &requests[0].body;
    assert!(
        field_position(upload_body, "target") < field_position(upload_body, "api_key"),
        "api_key sits after the fixed fields"
    );
    assert!(requests[1].path.starts_with("/download_file/"));
    for (name, value) in &requests[1].headers {
        assert!(
            !value.contains(API_KEY),
            "download header {name} carries the key"
        );
    }
}

#[tokio::test]
async fn upload_response_without_a_url_rejects_and_never_downloads_ipc_561() {
    let server = fake_server(vec![ScriptedResponse::status(200).json(r#"{"ok":true}"#)]).await;
    let error = document_output(&server, SourceLanguageSelection::Auto, None)
        .await
        .unwrap_err();
    assert_eq!(error.category(), ErrorCategory::InvalidProviderResponse);
    assert_eq!(
        error.parts().message,
        "libretranslate: /translate_file response missing translatedFileUrl"
    );
    assert_eq!(request_paths(&server), ["/translate_file".to_owned()]);
}

#[tokio::test]
async fn translated_file_url_off_origin_is_refused_before_contact_ipc_567() {
    let server = fake_server(vec![]).await;
    let off_origin = server.base_url.replace("127.0.0.1", "localhost");
    server.push_response(upload_ok(&format!("{off_origin}{DOWNLOAD_PATH}")));
    let error = document_output(&server, SourceLanguageSelection::Auto, Some(API_KEY))
        .await
        .unwrap_err();
    assert_eq!(error.category(), ErrorCategory::InvalidProviderResponse);
    assert_eq!(
        error.parts().message,
        "libretranslate: download URL is not on the configured endpoint origin"
    );
    assert!(!error.parts().message.contains(API_KEY));
    assert_eq!(request_paths(&server), ["/translate_file".to_owned()]);
}

#[tokio::test]
async fn download_declared_over_the_cap_is_refused_ipc_565() {
    let server = fake_server(vec![]).await;
    server.push_response(upload_ok(&server.url_for(DOWNLOAD_PATH)));
    server.push_response(ScriptedResponse::raw_wire(
        b"HTTP/1.1 200 Result\r\ncontent-length: 104857601\r\n\r\n",
    ));
    let error = document_output(&server, SourceLanguageSelection::Auto, None)
        .await
        .unwrap_err();
    assert_eq!(error.category(), ErrorCategory::InvalidProviderResponse);
    assert_eq!(
        error.parts().message,
        format!("libretranslate: downloaded file exceeds {MAX_DOCUMENT_DOWNLOAD_BYTES} bytes")
    );
}

#[tokio::test]
async fn upload_http_failures_map_through_the_libre_table_ipc_597() {
    for (status, detail, category) in [
        (
            400_u16,
            "Invalid request: file format not supported",
            ErrorCategory::UnsupportedDocumentType,
        ),
        (
            403,
            "Files translation are disabled on this server.",
            ErrorCategory::UnsupportedDocumentType,
        ),
        (403, "Invalid API key", ErrorCategory::AuthenticationFailure),
        (429, "Too many requests", ErrorCategory::RateLimited),
        (500, "boom", ErrorCategory::EndpointUnreachable),
    ] {
        let server = fake_server(vec![
            ScriptedResponse::status(status).json(&json!({ "error": detail }).to_string()),
        ])
        .await;
        let error = document_output(&server, SourceLanguageSelection::Auto, None)
            .await
            .unwrap_err();
        assert_eq!(error.category(), category, "status {status}");
        assert_eq!(
            error.parts().message,
            format!("libretranslate: http {status} {MESSAGE_SEPARATOR} {detail}")
        );
    }
}

#[tokio::test]
async fn document_probe_failure_never_breaks_the_boolean_ipc_849() {
    let server = fake_server(vec![
        ScriptedResponse::status(500).json(r#"{"error":"boom"}"#),
    ])
    .await;
    let (adapter, _reads) = build_adapter(libre_settings(&server.base_url), None);
    assert!(!adapter.supports_document_translation().await.unwrap());
}
