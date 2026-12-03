use serde_json::json;

use super::google_core;

#[tokio::test]
async fn google_select_rejects_the_provider_without_a_request() {
    let harness = google_core(vec![]).await;
    harness.switch_google_ok().await;
    let before = harness.server.request_count();
    let path = harness.dir.path().join("notes.txt");
    std::fs::write(&path, b"Hello").expect("write source file");
    let error = harness
        .core
        .document_select(path.to_str().expect("utf-8 path").to_owned())
        .await
        .expect_err("google has no documents");
    assert_eq!(error.category_id(), "unsupported_document_type");
    assert_eq!(
        error.parts().message,
        "provider \"google\" does not support document translation"
    );
    assert_eq!(harness.server.request_count(), before);
}

#[tokio::test]
async fn google_status_reports_unsupported_without_any_request() {
    let harness = google_core(vec![]).await;
    harness.switch_google_ok().await;
    let before = harness.server.request_count();
    let status = harness.core.document_status().await.expect("status");
    assert_eq!(
        serde_json::to_value(status).expect("json"),
        json!({
            "supported": false,
            "formats": [],
            "message": "Document translation not supported by this provider",
        })
    );
    assert_eq!(harness.server.request_count(), before);
}
