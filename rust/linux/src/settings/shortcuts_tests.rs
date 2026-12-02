use super::{RecorderSide, shortcuts_snapshot};
use crate::settings::copy;
use crate::settings::recorder::RecorderModel;
use crate::settings::state::SettingsState;

fn recorder(accelerator: &str) -> RecorderModel {
    RecorderModel::new(copy::PLATFORM_LINUX, accelerator)
}

#[test]
fn empty_accelerator_shows_the_record_hint_without_side_buttons() {
    let state = SettingsState::initial();
    let snapshot = shortcuts_snapshot(&state, &recorder(""), None);
    assert_eq!(snapshot.button_text, copy::RECORDER_UNSET);
    assert_eq!(snapshot.side_button, RecorderSide::Hidden);
}

#[test]
fn stored_default_renders_platform_formatted_with_clear() {
    let state = SettingsState::initial();
    let snapshot = shortcuts_snapshot(&state, &recorder("CommandOrControl+C+C"), None);
    assert_eq!(snapshot.button_text, "Ctrl+C+C");
    assert_eq!(snapshot.side_button, RecorderSide::Clear);
}

#[test]
fn recording_replaces_the_text_and_shows_cancel() {
    let state = SettingsState::initial();
    let mut model = recorder("CommandOrControl+C+C");
    model.toggle();
    let snapshot = shortcuts_snapshot(&state, &model, None);
    assert_eq!(snapshot.button_text, copy::RECORDER_RECORDING);
    assert_eq!(snapshot.side_button, RecorderSide::Cancel);
}

#[test]
fn unparseable_stored_accelerator_falls_back_to_the_raw_text() {
    let state = SettingsState::initial();
    let snapshot = shortcuts_snapshot(&state, &recorder("mystery combo"), None);
    assert_eq!(snapshot.button_text, "mystery combo");
    assert_eq!(snapshot.side_button, RecorderSide::Clear);
}

#[test]
fn enabled_switch_and_page_gates_follow_the_state() {
    let mut state = SettingsState::initial();
    state.app.shortcuts.quick_translate_enabled = false;
    let snapshot = shortcuts_snapshot(&state, &recorder("CommandOrControl+C+C"), None);
    assert!(!snapshot.enabled);
    assert!(!snapshot.controls_enabled);
    state.note_read_only("Settings can't be saved: nope");
    state.note_save_error("Error: nope");
    let snapshot = shortcuts_snapshot(&state, &recorder("CommandOrControl+C+C"), None);
    assert_eq!(
        snapshot.read_only_note.as_deref(),
        Some("Settings can't be saved: nope")
    );
    assert_eq!(snapshot.save_error.as_deref(), Some("Error: nope"));
}

#[test]
fn unavailable_note_reaches_the_snapshot_and_names_the_session() {
    let state = SettingsState::initial();
    let note = copy::chord_unavailable_session_note("Wayland");
    let snapshot = shortcuts_snapshot(&state, &recorder("CommandOrControl+C+C"), Some(&note));
    assert_eq!(snapshot.unavailable_reason.as_deref(), Some(note.as_str()));
    assert!(note.contains("Wayland"), "note names the session: {note}");
    let available = shortcuts_snapshot(&state, &recorder("CommandOrControl+C+C"), None);
    assert_eq!(available.unavailable_reason, None);
}
