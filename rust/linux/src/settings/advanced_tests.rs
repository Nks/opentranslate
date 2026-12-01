use super::advanced_snapshot;
use crate::settings::state::SettingsState;
use opentranslate_core::types::js_number::JsNumber;

#[test]
fn timeout_shows_the_stored_milliseconds() {
    let state = SettingsState::initial();
    assert_eq!(advanced_snapshot(&state).timeout, 15_000.0);
    let mut changed = SettingsState::initial();
    changed.app.advanced.request_timeout_ms = JsNumber::new(20_000.0);
    assert_eq!(advanced_snapshot(&changed).timeout, 20_000.0);
}

#[test]
fn controls_wait_for_the_first_load_and_notes_travel() {
    let state = SettingsState::initial();
    let snapshot = advanced_snapshot(&state);
    assert!(!snapshot.controls_enabled);
    let mut loaded = SettingsState::initial();
    loaded.apply_snapshot(crate::settings::test_support::saved_snapshot());
    loaded.note_save_error("Error: disk full");
    let snapshot = advanced_snapshot(&loaded);
    assert!(snapshot.controls_enabled);
    assert_eq!(snapshot.save_error.as_deref(), Some("Error: disk full"));
}
