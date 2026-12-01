use std::sync::Arc;
use std::time::Duration;

use opentranslate_core::error::ErrorCategory;
use tokio::sync::oneshot;

use crate::core_support::fake_provider::Reply;
use crate::core_support::{
    GOOGLE_LANGUAGES, both_providers, core_harness, provider_harness, switch_google_api_key_ok,
    switch_request,
};
use crate::support::{
    SETTINGS_DISABLED, UPLOAD_MAX_BYTES, auto_request, docs_dir, drop_file, drop_ok,
    libre_documents_harness, make_sparse, message, select_file, select_ok, select_with_settings,
    translate_full, write_source,
};

#[tokio::test]
async fn select_returns_the_given_path_with_real_names() {
    let harness = libre_documents_harness().await;
    let path = write_source(&harness, "Notes.TXT", b"Hello");
    let selection = select_ok(&harness, &path).await;
    assert_eq!(selection.file_path, path);
    assert_eq!(selection.file_name, "Notes.TXT");
    assert_eq!(selection.extension, ".txt");
    assert_eq!(
        harness.provider.paths().last().expect("probe"),
        "/frontend/settings"
    );
}

#[tokio::test]
async fn select_without_adapter_names_no_active_adapter() {
    let harness = core_harness();
    let error = harness
        .core
        .document_select("/abs/notes.txt".to_owned())
        .await
        .expect_err("no adapter");
    assert_eq!(error.category(), ErrorCategory::InternalAppError);
    assert_eq!(message(&error), "no active provider adapter");
}

#[tokio::test]
async fn a_pick_answered_by_the_file_layer_never_uses_the_drop_payload_text() {
    let harness = libre_documents_harness().await;
    let error = select_file(&harness, "").await.expect_err("not absolute");
    assert_eq!(message(&error), "document: file path must be absolute");
    assert_eq!(error.category(), ErrorCategory::InternalAppError);
}

#[tokio::test]
async fn drop_screenings_answer_the_group_d_texts() {
    let harness = libre_documents_harness().await;
    let dir = docs_dir(&harness);

    let missing = dir.join("secret-name.txt");
    let missing_error = drop_file(&harness, &missing.to_string_lossy())
        .await
        .expect_err("missing file");
    assert_eq!(
        message(&missing_error),
        "document: file could not be opened \u{2014} Pick the file again."
    );
    assert!(!message(&missing_error).contains("secret-name"));

    let folder = dir.join("folder.txt");
    std::fs::create_dir(&folder).expect("create dir");
    let folder_error = drop_file(&harness, &folder.to_string_lossy())
        .await
        .expect_err("directory");
    assert_eq!(
        message(&folder_error),
        "document: not a regular file \u{2014} Pick a document file."
    );

    let empty = write_source(&harness, "empty.txt", b"");
    let empty_error = drop_file(&harness, &empty).await.expect_err("empty file");
    assert_eq!(
        message(&empty_error),
        "document: file is empty \u{2014} Pick a non-empty document."
    );

    let huge = make_sparse(&harness, "huge.txt", UPLOAD_MAX_BYTES + 1);
    let size_error = drop_file(&harness, &huge).await.expect_err("too large");
    assert_eq!(
        message(&size_error),
        "document: file is too large \u{2014} Maximum size is 50 MiB."
    );

    let pdf = write_source(&harness, "report.pdf", b"x");
    let type_error = drop_file(&harness, &pdf).await.expect_err("unlisted ext");
    assert_eq!(
        message(&type_error),
        "document: unsupported file type \".pdf\" \u{2014} Supported formats: .txt"
    );

    for network in [
        "\\\\attacker\\share\\notes.txt",
        "//attacker/share/notes.txt",
    ] {
        let network_error = drop_file(&harness, network)
            .await
            .expect_err("network path");
        assert_eq!(
            message(&network_error),
            "document: network paths are not supported \u{2014} Copy the file to a local folder."
        );
    }
}

#[tokio::test]
async fn select_with_empty_formats_rejects_the_provider() {
    let harness = libre_documents_harness().await;
    let path = write_source(&harness, "notes.txt", b"Hello");
    let error = select_with_settings(&harness, &path, SETTINGS_DISABLED)
        .await
        .expect_err("empty formats");
    assert_eq!(error.category(), ErrorCategory::UnsupportedDocumentType);
    assert_eq!(
        message(&error),
        "provider \"libretranslate\" does not support document translation"
    );
}

#[tokio::test]
async fn formats_failure_keeps_the_previous_selection() {
    let harness = libre_documents_harness().await;
    let first_path = write_source(&harness, "a.txt", b"first");
    select_ok(&harness, &first_path).await;
    harness.provider.push(Reply::text(503, "down"));
    let second_path = write_source(&harness, "b.txt", b"second");
    let failure = select_file(&harness, &second_path)
        .await
        .expect_err("probe failed");
    assert_eq!(failure.category(), ErrorCategory::EndpointUnreachable);
    crate::support::queue_upload_ok(&harness);
    crate::support::queue_download(&harness);
    let done = harness
        .core
        .document_translate(&auto_request(&first_path, "ru"))
        .await
        .expect("selection of the first file still trusted");
    assert!(done.output_path.ends_with("/a.ru.translated.txt"));
}

#[tokio::test]
async fn only_the_latest_pick_is_translatable() {
    let harness = libre_documents_harness().await;
    let first_path = write_source(&harness, "a.txt", b"first");
    let second_path = write_source(&harness, "b.txt", b"second");
    drop_ok(&harness, &first_path).await;
    drop_ok(&harness, &second_path).await;
    let stale = harness
        .core
        .document_translate(&auto_request(&first_path, "ru"))
        .await
        .expect_err("superseded pick");
    assert_eq!(
        message(&stale),
        "document:translate: file was not selected through the document picker"
    );
    let done = translate_full(&harness, &auto_request(&second_path, "ru"))
        .await
        .expect("latest pick");
    assert!(done.output_path.ends_with("/b.ru.translated.txt"));
    assert_eq!(
        harness
            .provider
            .bodies()
            .iter()
            .filter(|body| body.contains("first"))
            .count(),
        0
    );
}

#[tokio::test]
async fn provider_switch_between_pick_and_translate_rejects() {
    let harness = libre_documents_harness().await;
    let path = write_source(&harness, "notes.txt", b"Hello");
    select_ok(&harness, &path).await;
    switch_google_api_key_ok(&harness).await;
    let error = harness
        .core
        .document_translate(&auto_request(&path, "ru"))
        .await
        .expect_err("adapter changed");
    assert_eq!(error.category(), ErrorCategory::InternalAppError);
    assert_eq!(
        message(&error),
        "document:translate: the provider changed since the file was selected \
         \u{2014} Select the file again."
    );
    assert!(
        !harness
            .provider
            .paths()
            .iter()
            .any(|request_path| request_path == "/translate_file"),
        "nothing uploaded"
    );
}

#[tokio::test]
async fn provider_changed_while_the_file_was_being_checked() {
    let harness = libre_documents_harness().await;
    let path = write_source(&harness, "notes.txt", b"Hello");
    let (release_sender, release) = oneshot::channel();
    harness
        .provider
        .push(Reply::json(200, crate::support::SETTINGS_TXT).gated(release));
    let selecting_core = Arc::clone(&harness.core);
    let selection_path = path.clone();
    let task = tokio::spawn(async move { selecting_core.document_select(selection_path).await });
    harness.provider.wait_for_requests(3).await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    let switching_core = Arc::clone(&harness.core);
    harness.provider.push(Reply::json(200, GOOGLE_LANGUAGES));
    switching_core
        .provider_switch(&switch_request("google"))
        .await
        .expect("switch");
    release_sender.send(()).expect("release gate");
    let error = task.await.expect("task").expect_err("provider changed");
    assert_eq!(
        message(&error),
        "document:select: the provider changed while the file was being checked \
         \u{2014} Select the file again."
    );
    let not_selected = harness
        .core
        .document_translate(&auto_request(&path, "ru"))
        .await
        .expect_err("failed pick stored nothing");
    assert_eq!(
        message(&not_selected),
        "document:translate: file was not selected through the document picker"
    );
}

#[tokio::test]
async fn google_select_rejects_the_provider_without_a_request() {
    let harness = provider_harness(vec![], both_providers).await;
    harness.provider.push(Reply::json(200, GOOGLE_LANGUAGES));
    harness
        .core
        .provider_switch(&switch_request("google"))
        .await
        .expect("switch");
    let before = harness.provider.request_count();
    let path = write_source(&harness, "notes.txt", b"Hello");
    let error = harness
        .core
        .document_select(path)
        .await
        .expect_err("google has no documents");
    assert_eq!(error.category(), ErrorCategory::UnsupportedDocumentType);
    assert_eq!(
        message(&error),
        "provider \"google\" does not support document translation"
    );
    assert_eq!(harness.provider.request_count(), before);
}
