use opentranslate_core::error::ErrorCategory;
use opentranslate_core::types::documents::DocumentTranslateRequest;
use serde_json::json;

use crate::core_support::fake_provider::Reply;
use crate::core_support::store_secret;
use crate::support::{
    DOWNLOAD_PATH, SETTINGS_DISABLED, TRANSLATED_BYTES, auto_request, drop_ok, explicit_request,
    libre_documents_harness, message, queue_download, queue_settings, queue_settings_txt,
    queue_upload_ok, select_ok, translate_full, translate_request, write_source,
};

const NOT_SELECTED: &str = "document:translate: file was not selected through the document picker";

#[tokio::test]
async fn drop_then_translate_uploads_downloads_and_writes_the_output() {
    let harness = libre_documents_harness().await;
    let source = write_source(&harness, "notes.txt", b"Hello document");
    drop_then_translate(&harness, &source, false).await;
}

async fn drop_then_translate(
    harness: &crate::core_support::ProviderHarness,
    source: &str,
    expect_key: bool,
) {
    drop_ok(harness, source).await;
    let done = translate_full(harness, &auto_request(source, "ru"))
        .await
        .expect("translate");
    assert_eq!(done.provider, "libretranslate");
    assert!(done.output_path.ends_with("/notes.ru.translated.txt"));
    assert_eq!(
        std::fs::read(&done.output_path).expect("read output"),
        TRANSLATED_BYTES
    );
    let upload = harness
        .provider
        .requests()
        .into_iter()
        .find(|request| request.path == "/translate_file")
        .expect("upload");
    assert_eq!(upload.method, "POST");
    assert!(upload.body.contains("name=\"file\""));
    assert!(upload.body.contains("filename=\"notes.txt\""));
    assert!(upload.body.contains("Hello document"));
    assert!(upload.body.contains("name=\"source\""));
    assert!(upload.body.contains("\r\n\r\nauto\r\n"));
    assert!(upload.body.contains("name=\"target\""));
    assert!(upload.body.contains("\r\n\r\nru\r\n"));
    if expect_key {
        assert!(upload.body.contains("name=\"api_key\""));
        assert!(upload.body.contains("doc-key-123"));
    } else {
        assert!(
            !upload.body.contains("api_key"),
            "no key without a stored secret"
        );
    }
    assert!(upload.header("authorization").is_none());
    let download = harness
        .provider
        .requests()
        .into_iter()
        .find(|request| request.path == DOWNLOAD_PATH)
        .expect("download");
    assert_eq!(download.method, "GET");
    assert!(
        !download.path.contains("api_key") && download.body.is_empty(),
        "the key never rides on the download: {}",
        download.path
    );
    assert!(download.header("authorization").is_none());
}

#[tokio::test]
async fn a_stored_key_rides_the_upload_but_never_the_download() {
    let harness = libre_documents_harness().await;
    store_secret(&harness.core, "libretranslate", "doc-key-123");
    let source = write_source(&harness, "notes.txt", b"Hello document");
    drop_then_translate(&harness, &source, true).await;
    let download = harness
        .provider
        .requests()
        .into_iter()
        .find(|request| request.path == DOWNLOAD_PATH)
        .expect("download");
    assert!(!download.path.contains("doc-key-123"));
    assert!(!download.body.contains("doc-key-123"));
}

#[tokio::test]
async fn an_explicit_source_code_uploads_as_the_code() {
    let harness = libre_documents_harness().await;
    let source = write_source(&harness, "notes.txt", b"Hello");
    select_ok(&harness, &source).await;
    queue_settings_txt(&harness);
    queue_upload_ok(&harness);
    queue_download(&harness);
    harness
        .core
        .document_translate(&explicit_request(&source, "en", "ru"))
        .await
        .expect("translate");
    let upload = harness
        .provider
        .requests()
        .into_iter()
        .find(|request| request.path == "/translate_file")
        .expect("upload");
    assert!(upload.body.contains("\r\n\r\nen\r\n"));
}

#[tokio::test]
async fn translate_reprobes_formats_and_rereads_current_bytes() {
    let harness = libre_documents_harness().await;
    let source = write_source(&harness, "notes.txt", b"old bytes");
    select_ok(&harness, &source).await;
    std::fs::write(&source, b"fresh bytes").expect("mutate source");
    let done = translate_full(&harness, &auto_request(&source, "ru"))
        .await
        .expect("translate");
    assert!(done.output_path.ends_with("/notes.ru.translated.txt"));
    assert_eq!(
        harness.provider.paths(),
        [
            "/languages",
            "/frontend/settings",
            "/frontend/settings",
            "/frontend/settings",
            "/translate_file",
            "/download_file/notes.txt",
        ]
    );
    let upload = harness
        .provider
        .bodies()
        .into_iter()
        .find(|body| body.contains("fresh bytes"))
        .expect("current bytes uploaded");
    assert!(!upload.contains("old bytes"));
}

#[tokio::test]
async fn translate_payload_rules_answer_the_invalid_payload_text() {
    let harness = libre_documents_harness().await;
    let selected = write_source(&harness, "notes.txt", b"Hello");
    select_ok(&harness, &selected).await;
    let before = harness.provider.request_count();
    let bad_source = json!({ "mode": "explicit", "code": "bad code" });
    for request in [
        auto_request("", "ru"),
        auto_request(&"x".repeat(4097), "ru"),
        auto_request(&format!("/{}", "\u{1F600}".repeat(2048)), "ru"),
        auto_request("/a\u{0}b.txt", "ru"),
        auto_request(&selected, "../../ru"),
        auto_request(&selected, &"a".repeat(36)),
        translate_request(&selected, &bad_source, "ru"),
    ] {
        let error = harness
            .core
            .document_translate(&request)
            .await
            .expect_err("invalid payload");
        assert_eq!(
            message(&error),
            "document:translate: invalid request payload"
        );
    }
    let boundary = auto_request(&format!("/a/{}", "b".repeat(4093)), "ru");
    let boundary_error = harness
        .core
        .document_translate(&boundary)
        .await
        .expect_err("a 4096 character path is inside the schema");
    assert_eq!(message(&boundary_error), NOT_SELECTED);
    let astral_boundary = auto_request(&format!("/{}x", "\u{1F600}".repeat(2047)), "ru");
    let astral_error = harness
        .core
        .document_translate(&astral_boundary)
        .await
        .expect_err("a 4096 UTF-16 unit path is inside the schema");
    assert_eq!(message(&astral_error), NOT_SELECTED);
    assert_eq!(harness.provider.request_count(), before);
}

#[tokio::test]
async fn serde_rejects_payload_shapes_the_zod_schema_rejects() {
    for payload in [
        json!({ "filePath": "/a.txt", "sourceLanguage": { "mode": "auto" }, "targetLanguage": "ru", "outputPath": "/x" }),
        json!({ "filePath": "/a.txt", "sourceLanguage": { "mode": "manual" }, "targetLanguage": "ru" }),
        json!({ "filePath": "/a.txt", "sourceLanguage": { "mode": "explicit" }, "targetLanguage": "ru" }),
        json!({ "filePath": "/a.txt", "targetLanguage": "ru" }),
        json!({ "filePath": 42, "sourceLanguage": { "mode": "auto" }, "targetLanguage": "ru" }),
    ] {
        assert!(
            serde_json::from_value::<DocumentTranslateRequest>(payload.clone()).is_err(),
            "must reject: {payload}"
        );
    }
}

#[tokio::test]
async fn translate_rejects_a_path_that_was_never_selected() {
    let harness = libre_documents_harness().await;
    let error = harness
        .core
        .document_translate(&auto_request("/abs/notes.txt", "ru"))
        .await
        .expect_err("no selection yet");
    assert_eq!(message(&error), NOT_SELECTED);
    assert_eq!(error.category(), ErrorCategory::InternalAppError);
    assert_eq!(harness.provider.paths().len(), 2);
}

#[tokio::test]
async fn translate_reprobes_formats_so_a_disabled_server_rejects_midflight() {
    let harness = libre_documents_harness().await;
    let source = write_source(&harness, "notes.txt", b"Hello");
    select_ok(&harness, &source).await;
    queue_settings(&harness, SETTINGS_DISABLED);
    let error = harness
        .core
        .document_translate(&auto_request(&source, "ru"))
        .await
        .expect_err("formats emptied");
    assert_eq!(error.category(), ErrorCategory::UnsupportedDocumentType);
    assert_eq!(
        message(&error),
        "provider \"libretranslate\" does not support document translation"
    );
    assert_eq!(harness.provider.paths().len(), 4);
}

#[tokio::test]
async fn upload_and_mapping_errors_pass_through_normalized() {
    let harness = libre_documents_harness().await;
    let source = write_source(&harness, "notes.txt", b"Hello");
    select_ok(&harness, &source).await;
    queue_settings_txt(&harness);
    harness.provider.push(Reply::json(200, r#"{"ok":true}"#));
    let missing_url = harness
        .core
        .document_translate(&auto_request(&source, "ru"))
        .await
        .expect_err("no download url");
    assert_eq!(
        missing_url.category(),
        ErrorCategory::InvalidProviderResponse
    );
    assert!(
        message(&missing_url)
            .contains("libretranslate: /translate_file response missing translatedFileUrl"),
        "{}",
        message(&missing_url)
    );

    queue_settings_txt(&harness);
    harness.provider.push(Reply::text(429, "Too many requests"));
    let limited = harness
        .core
        .document_translate(&auto_request(&source, "ru"))
        .await
        .expect_err("rate limited");
    assert_eq!(limited.category(), ErrorCategory::RateLimited);
    assert!(
        message(&limited).starts_with("libretranslate: http 429"),
        "{}",
        message(&limited)
    );
    assert!(
        !harness
            .provider
            .paths()
            .iter()
            .any(|path| path.contains("/download_file/"))
    );
}
