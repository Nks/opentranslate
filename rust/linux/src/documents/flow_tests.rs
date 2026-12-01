use super::DroppedItem;
use crate::documents::state::DocumentsState;
use crate::documents::test_support::{
    FakeDocumentsPort, FakeRevealer, app_error, harness, harness_with, harness_with_revealer, pick,
    status, translate_response,
};
use opentranslate_core::types::translation::SourceLanguageSelection;
use serde_json::json;

#[test]
fn a_healthy_status_call_lands_the_provider_answer() {
    let port = FakeDocumentsPort::default();
    port.status_outcomes.borrow_mut().push(Ok(status(
        true,
        &[".txt"],
        "Document translation available",
    )));
    let h = harness(port);
    h.session.check_support();
    let state = h.state.borrow();
    assert!(state.supported());
    assert!(!state.checking);
    assert_eq!(state.formats(), vec![".txt".to_owned()]);
}

#[test]
fn a_failed_status_call_clears_the_result_and_toasts_use_document_translation_106_119() {
    let port = FakeDocumentsPort::default();
    port.status_outcomes
        .borrow_mut()
        .push(Err(app_error("libretranslate: network error - down")));
    let mut state = DocumentsState::initial();
    state.status = Some(status(true, &[".txt"], "Document translation available"));
    let h = harness_with(port, state);
    h.session.check_support();
    let state = h.state.borrow();
    assert!(state.status.is_none());
    assert!(state.status_error.is_some());
    assert_eq!(h.host.failures.borrow().len(), 1);
}

#[test]
fn a_provider_change_resets_the_document_state_use_document_translation_121_126() {
    let port = FakeDocumentsPort::default();
    port.status_outcomes.borrow_mut().push(Ok(status(
        true,
        &[".txt"],
        "Document translation available",
    )));
    let mut state = DocumentsState::initial();
    state.selection = Some(pick("/tmp/notes.txt", "notes.txt", ".txt"));
    state.output_path = Some("/tmp/notes.de.translated.txt".to_owned());
    let h = harness_with(port, state);
    h.session.provider_changed();
    let state = h.state.borrow();
    assert!(state.selection.is_none());
    assert!(state.output_path.is_none());
    assert!(state.supported());
}

#[test]
fn picking_a_file_selects_it_and_clears_the_previous_result_use_document_translation_100_104() {
    let port = FakeDocumentsPort::default();
    port.select_outcomes
        .borrow_mut()
        .push(Ok(pick("/tmp/notes.txt", "notes.txt", ".txt")));
    let mut state = DocumentsState::initial();
    state.output_path = Some("stale".to_owned());
    let h = harness_with(port, state);
    h.session.pick("/tmp/notes.txt".to_owned());
    let state = h.state.borrow();
    assert_eq!(*h.port.selects.borrow(), vec!["/tmp/notes.txt".to_owned()]);
    assert_eq!(state.file_name(), "notes.txt");
    assert!(state.output_path.is_none());
}

#[test]
fn a_pick_while_translating_is_ignored_use_document_translation_129_131() {
    let port = FakeDocumentsPort::default();
    port.select_outcomes
        .borrow_mut()
        .push(Ok(pick("/tmp/notes.txt", "notes.txt", ".txt")));
    let mut state = DocumentsState::initial();
    state.translating = true;
    let h = harness_with(port, state);
    h.session.pick("/tmp/notes.txt".to_owned());
    assert!(h.port.selects.borrow().is_empty());
}

#[test]
fn a_drop_on_an_unsupported_provider_reports_the_status_message_use_document_translation_144_177() {
    let h = harness(FakeDocumentsPort::default());
    h.session
        .drop(vec![DroppedItem::File("/tmp/notes.txt".to_owned())]);
    let state = h.state.borrow();
    assert_eq!(
        state.error.as_ref().map(|e| e.short.as_str()),
        Some("Unable to check document support")
    );
    assert_eq!(
        state.error.as_ref().map(|e| e.category.as_str()),
        Some("unsupported_document_type")
    );
}

#[test]
fn two_dropped_files_ask_for_exactly_one_use_document_translation_158_162() {
    let port = FakeDocumentsPort::default();
    port.status_outcomes.borrow_mut().push(Ok(status(
        true,
        &[".txt"],
        "Document translation available",
    )));
    let h = harness(port);
    h.session.check_support();
    h.session.drop(vec![
        DroppedItem::File("/tmp/a.txt".to_owned()),
        DroppedItem::File("/tmp/b.txt".to_owned()),
    ]);
    assert_eq!(
        h.state.borrow().error.as_ref().map(|e| e.short.as_str()),
        Some("Drop exactly one file.")
    );
}

#[test]
fn a_path_less_drop_says_it_is_not_a_file() {
    let port = FakeDocumentsPort::default();
    port.status_outcomes.borrow_mut().push(Ok(status(
        true,
        &[".txt"],
        "Document translation available",
    )));
    let h = harness(port);
    h.session.check_support();
    h.session.drop(vec![DroppedItem::NotAFile]);
    assert_eq!(
        h.state.borrow().error.as_ref().map(|e| e.short.as_str()),
        Some("The dropped item is not a file. Drop a file from your computer.")
    );
}

#[test]
fn a_dropped_file_goes_through_the_drop_channel() {
    let port = FakeDocumentsPort::default();
    port.status_outcomes.borrow_mut().push(Ok(status(
        true,
        &[".txt"],
        "Document translation available",
    )));
    port.drop_outcomes
        .borrow_mut()
        .push(Ok(pick("/tmp/notes.txt", "notes.txt", ".txt")));
    let h = harness(port);
    h.session.check_support();
    h.session
        .drop(vec![DroppedItem::File("/tmp/notes.txt".to_owned())]);
    assert_eq!(*h.port.drops.borrow(), vec!["/tmp/notes.txt".to_owned()]);
    assert_eq!(h.state.borrow().file_name(), "notes.txt");
}

#[test]
fn translate_uses_the_selected_file_and_reports_the_output_path() {
    let port = FakeDocumentsPort::default();
    port.status_outcomes.borrow_mut().push(Ok(status(
        true,
        &[".txt"],
        "Document translation available",
    )));
    port.select_outcomes
        .borrow_mut()
        .push(Ok(pick("/tmp/notes.txt", "notes.txt", ".txt")));
    port.translate_outcomes
        .borrow_mut()
        .push(Ok(translate_response("/tmp/notes.de.translated.txt")));
    let h = harness(port);
    h.session.check_support();
    h.session.pick("/tmp/notes.txt".to_owned());
    let request = crate::documents::state::translate_request(
        "/tmp/notes.txt",
        &SourceLanguageSelection::Auto,
        "de",
    );
    h.session.translate(request);
    let state = h.state.borrow();
    assert_eq!(
        state.output_path.as_deref(),
        Some("/tmp/notes.de.translated.txt")
    );
    assert!(!state.translating);
    let sent = h.port.translate_requests.borrow();
    assert_eq!(
        serde_json::to_value(&sent[0]).unwrap_or(json!(null)),
        json!({
            "filePath": "/tmp/notes.txt",
            "sourceLanguage": { "mode": "auto" },
            "targetLanguage": "de"
        })
    );
}

#[test]
fn translate_blocked_reasons_keep_the_request_from_the_core_use_document_translation_179_185() {
    let h = harness(FakeDocumentsPort::default());
    let request = crate::documents::state::translate_request(
        "/tmp/notes.txt",
        &SourceLanguageSelection::Auto,
        "de",
    );
    h.session.translate(request);
    assert!(h.port.translate_requests.borrow().is_empty());
}

#[test]
fn reveal_opens_the_folder_of_the_core_output_path() {
    let port = FakeDocumentsPort::default();
    port.reveal_outcomes
        .borrow_mut()
        .push(Ok("/tmp/notes.de.translated.txt".to_owned()));
    let revealer = std::rc::Rc::new(FakeRevealer::default());
    let h = harness_with_revealer(port, revealer, DocumentsState::initial());
    h.session.reveal();
    assert_eq!(
        *h.revealer.revealed.borrow(),
        vec!["/tmp/notes.de.translated.txt".to_owned()]
    );
    assert!(h.state.borrow().error.is_none());
}

#[test]
fn reveal_without_a_previous_output_shows_the_core_error() {
    let port = FakeDocumentsPort::default();
    port.reveal_outcomes.borrow_mut().push(Err(app_error(
        "document:reveal: no translated file to show yet",
    )));
    let h = harness(port);
    h.session.reveal();
    let state = h.state.borrow();
    let error = state.error.as_ref().expect("error panel");
    assert_eq!(error.category, "internal_app_error");
}

#[test]
fn a_failing_folder_launcher_surfaces_an_error_panel() {
    let port = FakeDocumentsPort::default();
    port.reveal_outcomes
        .borrow_mut()
        .push(Ok("/tmp/notes.de.translated.txt".to_owned()));
    let revealer = std::rc::Rc::new(FakeRevealer::default());
    *revealer.fail_with.borrow_mut() = Some("No application knows how to open file://".to_owned());
    let h = harness_with_revealer(port, revealer, DocumentsState::initial());
    h.session.reveal();
    let state = h.state.borrow();
    let error = state.error.as_ref().expect("reveal error");
    assert_eq!(error.category, "unknown");
    assert!(error.short.starts_with("No application knows how to open"));
}
