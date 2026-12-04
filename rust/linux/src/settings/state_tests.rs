use super::{ProviderSlice, ProviderTestOutcome, SettingsState};

fn outcome(message: &str, healthy: bool) -> ProviderTestOutcome {
    ProviderTestOutcome {
        message: message.to_owned(),
        healthy,
    }
}
use opentranslate_core::types::providers::ProviderValue;
use opentranslate_core::types::settings::{AppSettings, ProvidersFile, SettingsSnapshot, Theme};

#[test]
fn defaults_match_the_shipped_settings_schema() {
    let app = AppSettings::default();
    assert_eq!(app.theme, Theme::System);
    assert_eq!(app.debounce_ms, 350);
    assert!(app.history_enabled);
    assert_eq!(
        app.shortcuts.quick_translate,
        "CommandOrControl+C+C".to_owned()
    );
}

#[test]
fn stored_slices_round_trip_and_absent_slices_read_as_empty() {
    let mut state = SettingsState::initial();
    let mut slice = ProviderSlice::new();
    slice.insert("enabled".to_owned(), ProviderValue::from(true));
    state.store_slice("google", slice);
    assert_eq!(
        state.slice("google")["enabled"],
        ProviderValue::Boolean { value: true }
    );
    assert!(state.slice("absent").is_empty());
}

#[test]
fn stale_window_drops_typed_secrets_but_keeps_results() {
    let mut state = SettingsState::initial();
    state.set_typed_secret("google", "apiKey", "abc");
    state
        .test_results
        .insert("google".to_owned(), outcome("OK", true));
    state.set_stale();
    assert!(state.typed_secrets.is_empty());
    assert!(!state.loaded);
    assert!(state.test_results.contains_key("google"));
}

#[test]
fn snapshot_load_refreshes_app_slices_and_clears_typed_text() {
    let mut state = SettingsState::initial();
    state.set_typed_secret("google", "apiKey", "abc");
    let snapshot = SettingsSnapshot {
        app: AppSettings::default(),
        providers: ProvidersFile::default(),
    };
    state.apply_snapshot(snapshot);
    assert!(state.loaded);
    assert!(state.typed_secrets.is_empty());
}

#[test]
fn one_pick_may_be_in_flight_and_it_is_per_field() {
    let mut state = SettingsState::initial();
    state.start_pick("google", "credentialsJsonPath");
    assert!(state.any_pick_in_flight());
    assert!(state.is_picking("google", "credentialsJsonPath"));
    assert!(!state.is_picking("google", "projectId"));
    assert!(!state.is_picking("libretranslate", "credentialsJsonPath"));
    assert_eq!(
        state.picking_field.as_deref(),
        Some("google.credentialsJsonPath")
    );
    state.end_pick();
    assert!(!state.any_pick_in_flight());
    assert!(!state.is_picking("google", "credentialsJsonPath"));
}

#[test]
fn save_error_note_survives_until_cleared() {
    let mut state = SettingsState::initial();
    assert!(state.save_error.is_none());
    state.note_save_error("Error: boom");
    assert_eq!(state.save_error.as_deref(), Some("Error: boom"));
    state.clear_save_error();
    assert!(state.save_error.is_none());
}

#[test]
fn starting_a_test_clears_the_previous_result() {
    let mut state = SettingsState::initial();
    state
        .test_results
        .insert("google".to_owned(), outcome("old", false));
    state.start_test("google");
    assert!(state.is_testing("google"));
    assert!(!state.test_results.contains_key("google"));
    state.finish_test("google", outcome("new", true));
    assert!(!state.is_testing("google"));
    assert_eq!(state.test_results["google"], outcome("new", true));
}
