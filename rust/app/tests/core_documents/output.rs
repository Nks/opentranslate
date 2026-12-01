use opentranslate_core::error::{CoreError, ErrorCategory};

use crate::core_support::fake_provider::Reply;
use crate::core_support::switch_google_api_key_ok;
use crate::support::{
    TRANSLATED_BYTES, auto_request, docs_dir, entry_names, libre_documents_harness, message,
    queue_settings, queue_settings_txt, select_ok, translate_full, write_source,
};

const NOTHING_TO_REVEAL: &str = "document:reveal: no translated file to show yet";

fn reveal(core: &opentranslate_core::core::Core) -> String {
    core.document_reveal_target().expect("reveal")
}

#[tokio::test]
async fn reveal_before_the_first_success_and_after_it() {
    let harness = libre_documents_harness().await;
    let nothing: CoreError = harness
        .core
        .document_reveal_target()
        .expect_err("nothing revealed yet");
    assert_eq!(message(&nothing), NOTHING_TO_REVEAL);
    assert_eq!(nothing.category(), ErrorCategory::InternalAppError);

    let source = write_source(&harness, "notes.txt", b"Hello");
    select_ok(&harness, &source).await;
    let done = translate_full(&harness, &auto_request(&source, "ru"))
        .await
        .expect("translate");
    assert!(done.output_path.ends_with("/notes.ru.translated.txt"));
    assert_eq!(reveal(&harness.core), done.output_path);
    assert_eq!(
        std::fs::read(&done.output_path).expect("output bytes"),
        TRANSLATED_BYTES
    );
    assert_eq!(
        entry_names(&docs_dir(&harness)),
        ["notes.ru.translated.txt".to_owned(), "notes.txt".to_owned()]
    );
}

#[tokio::test]
async fn the_output_name_keeps_the_extension_case() {
    let harness = libre_documents_harness().await;
    let source = write_source(&harness, "Report.TXT", b"Hello");
    select_ok(&harness, &source).await;
    let done = translate_full(&harness, &auto_request(&source, "ru"))
        .await
        .expect("translate");
    assert!(done.output_path.ends_with("/Report.ru.translated.TXT"));
    assert_eq!(reveal(&harness.core), done.output_path);
}

#[tokio::test]
async fn reveal_survives_a_new_selection_a_failure_and_a_provider_switch() {
    let harness = libre_documents_harness().await;
    let first = write_source(&harness, "notes.txt", b"Hello");
    select_ok(&harness, &first).await;
    let done = translate_full(&harness, &auto_request(&first, "ru"))
        .await
        .expect("translate");
    let second = write_source(&harness, "second.txt", b"Hello again");
    select_ok(&harness, &second).await;
    assert_eq!(
        reveal(&harness.core),
        done.output_path,
        "a new selection does not move the reveal target"
    );

    queue_settings_txt(&harness);
    harness.provider.push(Reply::text(429, "Too many requests"));
    harness
        .core
        .document_translate(&auto_request(&second, "ru"))
        .await
        .expect_err("rate limited");
    assert_eq!(
        reveal(&harness.core),
        done.output_path,
        "a failed translate does not move the reveal target"
    );

    switch_google_api_key_ok(&harness).await;
    assert_eq!(
        reveal(&harness.core),
        done.output_path,
        "a provider switch does not move the reveal target"
    );
}

#[tokio::test]
async fn an_occupied_output_path_maps_to_the_save_text_with_no_path_or_partial() {
    let harness = libre_documents_harness().await;
    let source = write_source(&harness, "notes.txt", b"Hello");
    select_ok(&harness, &source).await;
    let docs = docs_dir(&harness);
    std::fs::create_dir(docs.join("notes.ru.translated.txt")).expect("occupy the output name");
    queue_settings(&harness, crate::support::SETTINGS_TXT);
    crate::support::queue_upload_ok(&harness);
    crate::support::queue_download(&harness);
    let error = harness
        .core
        .document_translate(&auto_request(&source, "ru"))
        .await
        .expect_err("cannot replace a directory");
    assert_eq!(error.category(), ErrorCategory::InternalAppError);
    assert_eq!(
        message(&error),
        "document: could not save the translated file (EISDIR) \
         \u{2014} Check that the folder is writable and has free space."
    );
    assert_eq!(error.parts().detail.as_deref(), Some("EISDIR"));
    assert!(error.parts().app_text.contains("translated file ()"));
    assert!(!message(&error).contains(&docs.to_string_lossy().into_owned()));
    assert_eq!(
        entry_names(&docs),
        ["notes.ru.translated.txt".to_owned(), "notes.txt".to_owned()]
    );
    let nothing = harness
        .core
        .document_reveal_target()
        .expect_err("the failed translate wrote nothing to reveal");
    assert_eq!(message(&nothing), NOTHING_TO_REVEAL);
}
