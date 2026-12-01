use crate::support::{drop_file, libre_documents_harness, message};

#[tokio::test]
async fn drop_payload_guards_answer_before_any_probe() {
    let harness = libre_documents_harness().await;
    let before = harness.provider.request_count();
    for payload in [
        String::new(),
        "x".repeat(4097),
        format!("/{}", "\u{1F600}".repeat(2048)),
        "/a\u{0}b.txt".to_owned(),
    ] {
        let error = harness
            .core
            .document_drop(payload)
            .await
            .expect_err("invalid payload");
        assert_eq!(
            message(&error),
            "document:drop: invalid request payload",
            "category {:?}",
            error.category()
        );
    }
    assert_eq!(harness.provider.request_count(), before);
}

#[tokio::test]
async fn a_drop_path_at_the_utf16_limit_passes_the_guard() {
    let harness = libre_documents_harness().await;
    let at_limit = format!("/{}x", "\u{1F600}".repeat(2047));
    let error = drop_file(&harness, &at_limit)
        .await
        .expect_err("missing file");
    assert_eq!(
        message(&error),
        "document: file could not be opened \u{2014} Pick the file again.",
        "the drop guard must count UTF-16 units like JavaScript"
    );
}
