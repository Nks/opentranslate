use super::{
    ControlSnapshot, general_snapshot, providers_snapshot, retention_at, retention_index, theme_at,
    theme_index,
};
use crate::settings::copy;
use crate::settings::state::{ProviderTestOutcome, SettingsState};
use crate::settings::test_support::{google_descriptor, saved_snapshot};
use opentranslate_core::types::providers::ProviderDescriptorDto;
use opentranslate_core::types::settings::{HistoryRetentionMode, Theme};
use serde_json::json;

fn state_with_google() -> SettingsState {
    let mut state = SettingsState::initial();
    state.descriptors = vec![google_descriptor()];
    state.store_slice(
        "google",
        serde_json::from_value(json!({
            "enabled": true,
            "authMode": "service-account",
            "projectId": "demo",
            "credentialsJsonPath": "",
            "edition": "advanced",
            "location": null,
            "requestTimeoutMs": 15000
        }))
        .expect("object"),
    );
    state
}

fn field_of<'a>(snapshot: &'a super::ProvidersSnapshot, key: &str) -> &'a super::FieldSnapshot {
    snapshot.providers[0]
        .fields
        .iter()
        .find(|entry| entry.form_key == format!("google.{key}"))
        .expect("field")
}

#[test]
fn general_snapshot_indexes_match_the_option_orders() {
    let mut state = SettingsState::initial();
    assert_eq!(general_snapshot(&state, false).theme_index, 0);
    assert_eq!(general_snapshot(&state, false).retention_index, 0);
    state.app.theme = Theme::Dark;
    state.app.history_retention_mode = HistoryRetentionMode::Last100Entries;
    state.app.history_enabled = false;
    state.app.debounce_ms = 600;
    let snapshot = general_snapshot(&state, false);
    assert_eq!(snapshot.theme_index, 2);
    assert_eq!(snapshot.retention_index, 2);
    assert!(!snapshot.history_enabled);
    assert_eq!(snapshot.debounce, 600.0);
    assert_eq!(theme_at(theme_index(Theme::Light)), Theme::Light);
    assert_eq!(
        retention_at(retention_index(HistoryRetentionMode::Last30Days)),
        HistoryRetentionMode::Last30Days
    );
}

#[test]
fn tray_note_label_follows_the_missing_host_flag() {
    let state = SettingsState::initial();
    let on = general_snapshot(&state, true);
    assert_eq!(
        on.tray_note.as_deref(),
        Some(super::super::copy::TRAY_HOST_NOTE)
    );
    assert!(general_snapshot(&state, false).tray_note.is_none());
}

#[test]
fn file_and_edition_rows_hide_for_api_key_mode_and_location_for_basic() {
    let snapshot = providers_snapshot(&state_with_google());
    assert!(field_of(&snapshot, "credentialsJsonPath").visible);
    assert!(field_of(&snapshot, "edition").visible);
    assert!(field_of(&snapshot, "location").visible);
    let mut api_key_state = state_with_google();
    api_key_state.store_slice(
        "google",
        serde_json::from_value(json!({ "authMode": "api-key", "edition": "basic" }))
            .expect("object"),
    );
    let snapshot = providers_snapshot(&api_key_state);
    assert!(!field_of(&snapshot, "credentialsJsonPath").visible);
    assert!(!field_of(&snapshot, "edition").visible);
    assert!(!field_of(&snapshot, "location").visible);
    let mut basic_state = state_with_google();
    basic_state.store_slice(
        "google",
        serde_json::from_value(json!({ "authMode": "service-account", "edition": "basic" }))
            .expect("object"),
    );
    let snapshot = providers_snapshot(&basic_state);
    assert!(field_of(&snapshot, "credentialsJsonPath").visible);
    assert!(!field_of(&snapshot, "location").visible);
}

#[test]
fn control_snapshots_carry_the_field_values() {
    let snapshot = providers_snapshot(&state_with_google());
    assert_eq!(
        field_of(&snapshot, "enabled").control,
        ControlSnapshot::Switch { active: true }
    );
    assert_eq!(
        field_of(&snapshot, "authMode").control,
        ControlSnapshot::Combo { selected: 0 }
    );
    assert_eq!(
        field_of(&snapshot, "edition").control,
        ControlSnapshot::Combo { selected: 1 }
    );
    assert_eq!(
        field_of(&snapshot, "projectId").control,
        ControlSnapshot::Text {
            text: "demo".to_owned()
        }
    );
    assert_eq!(
        field_of(&snapshot, "requestTimeoutMs").control,
        ControlSnapshot::Spin { value: 15000.0 }
    );
    match &field_of(&snapshot, "credentialsJsonPath").control {
        ControlSnapshot::FilePath {
            text,
            browse_enabled,
            error,
        } => {
            assert_eq!(text, "");
            assert!(browse_enabled);
            assert!(error.is_none());
        }
        other => panic!("unexpected control {other:?}"),
    }
}

#[test]
fn only_the_picking_row_disables_its_browse_button() {
    let descriptor: ProviderDescriptorDto = serde_json::from_value(json!({
        "id": "dual",
        "displayName": "Dual File",
        "description": "Two file paths.",
        "settingsFields": [
            { "key": "firstPath", "label": "First file", "type": "file-path", "required": false, "group": "general" },
            { "key": "secondPath", "label": "Second file", "type": "file-path", "required": false, "group": "general" }
        ],
        "secretFields": []
    }))
    .expect("fixture descriptor");
    let mut state = SettingsState::initial();
    state.descriptors = vec![descriptor];
    state.start_pick("dual", "firstPath");
    let snapshot = providers_snapshot(&state);
    let browse_enabled = |key: &str| {
        let field = snapshot.providers[0]
            .fields
            .iter()
            .find(|entry| entry.form_key == format!("dual.{key}"))
            .expect("field");
        match &field.control {
            ControlSnapshot::FilePath { browse_enabled, .. } => *browse_enabled,
            other => panic!("unexpected control {other:?}"),
        }
    };
    assert!(!browse_enabled("firstPath"));
    assert!(browse_enabled("secondPath"));
}

#[test]
fn file_error_and_pick_locks_appear_on_the_field_snapshot() {
    let mut state = state_with_google();
    state.set_file_error(
        "google",
        "credentialsJsonPath",
        Some("too-large".to_owned()),
    );
    state.start_pick("google", "credentialsJsonPath");
    let snapshot = providers_snapshot(&state);
    let field = field_of(&snapshot, "credentialsJsonPath");
    match &field.control {
        ControlSnapshot::FilePath {
            browse_enabled,
            error,
            ..
        } => {
            assert!(!browse_enabled);
            assert_eq!(error.as_deref(), Some("too-large"));
        }
        other => panic!("unexpected control {other:?}"),
    }
    assert_eq!(
        snapshot.providers[0].picking.as_deref(),
        Some("google.credentialsJsonPath")
    );
}

#[test]
fn secret_rows_show_stored_state_notes_and_typed_text_only() {
    let mut state = state_with_google();
    state.set_secret_presence("google", true);
    state.ephemeral_providers.insert("google".to_owned());
    state.set_typed_secret("google", "apiKey", "typed");
    let snapshot = providers_snapshot(&state);
    let secret = &snapshot.providers[0].secrets[0];
    assert!(secret.stored);
    assert!(secret.vault_note);
    assert_eq!(secret.typed_text, "typed");
    assert!(snapshot.providers[0].general_visible);
    assert!(snapshot.providers[0].credentials_visible);
    assert!(snapshot.providers[0].advanced_visible);
}

#[test]
fn test_result_coloring_follows_the_typed_check_outcome() {
    let mut state = state_with_google();
    state.start_test("google");
    let snapshot = providers_snapshot(&state);
    assert!(snapshot.providers[0].testing);
    assert!(snapshot.providers[0].test_result.is_none());
    state.finish_test(
        "google",
        ProviderTestOutcome {
            message: copy::test_result_ok(3),
            healthy: true,
        },
    );
    let snapshot = providers_snapshot(&state);
    assert!(!snapshot.providers[0].testing);
    assert!(snapshot.providers[0].test_result_green);
    state.finish_test(
        "google",
        ProviderTestOutcome {
            message: "google: no access token returned by auth client".to_owned(),
            healthy: false,
        },
    );
    let snapshot = providers_snapshot(&state);
    assert!(!snapshot.providers[0].test_result_green);
}

#[test]
fn empty_registry_flag_shows_the_no_providers_notice() {
    let state = SettingsState::initial();
    assert!(providers_snapshot(&state).empty);
    let state = state_with_google();
    assert!(!providers_snapshot(&state).empty);
}

#[test]
fn read_only_note_travels_to_the_general_snapshot() {
    let mut state = SettingsState::initial();
    assert!(general_snapshot(&state, false).read_only_note.is_none());
    state.note_read_only("Settings can't be saved: nope");
    assert_eq!(
        general_snapshot(&state, false).read_only_note.as_deref(),
        Some("Settings can't be saved: nope")
    );
}

#[test]
fn controls_stay_disabled_until_the_first_load_lands() {
    let state = SettingsState::initial();
    assert!(!general_snapshot(&state, false).controls_enabled);
    assert!(!providers_snapshot(&state).controls_enabled);
    let mut loaded = SettingsState::initial();
    loaded.apply_snapshot(saved_snapshot());
    assert!(general_snapshot(&loaded, false).controls_enabled);
    assert!(providers_snapshot(&loaded).controls_enabled);
    loaded.set_stale();
    assert!(!general_snapshot(&loaded, false).controls_enabled);
    assert!(!providers_snapshot(&loaded).controls_enabled);
}

#[test]
fn save_error_note_travels_to_both_snapshots() {
    let mut state = SettingsState::initial();
    assert!(general_snapshot(&state, false).save_error.is_none());
    state.note_save_error("Error: disk full");
    assert_eq!(
        general_snapshot(&state, false).save_error.as_deref(),
        Some("Error: disk full")
    );
    assert_eq!(
        providers_snapshot(&state).save_error.as_deref(),
        Some("Error: disk full")
    );
}
