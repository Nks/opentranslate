use super::adopt_saved_state;
use super::apply_start_state;
use super::fixtures::{
    base_snapshot, choice, descriptor, empty_providers_snapshot, provider_ids, selection, snapshot,
    state_with_window_selection,
};
use crate::model::state::UiState;
use crate::provider_switch::{RememberedSave, switch_is_stale};
use crate::settings::SavedChange;
use opentranslate_core::types::settings::{GoogleSettings, LibreSettings, ProvidersFile, Theme};
use opentranslate_core::types::translation::SourceLanguageSelection;

#[test]
fn a_save_for_the_counted_provider_switches_it_even_after_the_save_disabled_it() {
    assert_eq!(
        choice(
            Some("google"),
            &["google"],
            &SavedChange::Provider("google".to_owned())
        ),
        Some("google".to_owned())
    );
    assert_eq!(
        choice(
            Some("google"),
            &[],
            &SavedChange::Provider("google".to_owned())
        ),
        Some("google".to_owned())
    );
    assert_eq!(
        choice(
            Some("google"),
            &["google"],
            &SavedChange::Secret("google".to_owned())
        ),
        Some("google".to_owned())
    );
}

#[test]
fn with_a_counted_provider_only_a_save_for_that_very_provider_returns_a_switch() {
    let enabled = ["google", "libretranslate"];
    assert_eq!(
        choice(
            Some("libretranslate"),
            &enabled,
            &SavedChange::Provider("libretranslate".to_owned())
        ),
        Some("libretranslate".to_owned())
    );
    assert_eq!(
        choice(
            Some("libretranslate"),
            &enabled,
            &SavedChange::Provider("google".to_owned())
        ),
        None
    );
    assert_eq!(
        choice(Some("libretranslate"), &enabled, &SavedChange::App),
        None
    );
}

#[test]
fn a_save_of_another_setting_with_a_counted_provider_switches_nothing() {
    assert_eq!(choice(Some("google"), &["google"], &SavedChange::App), None);
    assert_eq!(
        choice(
            Some("google"),
            &["google"],
            &SavedChange::Secret("libretranslate".to_owned())
        ),
        None
    );
    assert_eq!(
        choice(
            Some("google"),
            &["google", "libretranslate"],
            &SavedChange::Provider("libretranslate".to_owned())
        ),
        None
    );
}

#[test]
fn with_no_counted_provider_any_save_switches_to_the_first_enabled_or_nothing() {
    assert_eq!(
        choice(
            None,
            &["libretranslate", "google"],
            &SavedChange::Provider("libretranslate".to_owned())
        ),
        Some("libretranslate".to_owned())
    );
    assert_eq!(
        choice(None, &["google"], &SavedChange::App),
        Some("google".to_owned())
    );
    assert_eq!(
        choice(None, &[], &SavedChange::Provider("google".to_owned())),
        None
    );
}

#[test]
fn a_provider_save_adopts_enabled_ids_and_debounce_never_the_window_selection() {
    let mut state = state_with_window_selection();
    let mut saved = base_snapshot();
    saved.providers.google.enabled = false;
    adopt_saved_state(&mut state, &saved);
    assert_eq!(
        state.enabled_provider_ids,
        provider_ids(&["libretranslate"])
    );
    assert_eq!(state.debounce_ms, 600.0);
    assert_eq!(state.active_provider_id.as_deref(), Some("google"));
    assert_eq!(
        state.pair.source,
        SourceLanguageSelection::Explicit {
            code: "fr".to_owned()
        }
    );
    assert_eq!(state.pair.target.as_deref(), Some("de"));
    assert_eq!(state.target_history, provider_ids(&["ru"]));
}

#[test]
fn a_reset_takes_everything_as_at_start_including_selection_and_history() {
    let mut state = state_with_window_selection();
    let choice = apply_start_state(&mut state, &base_snapshot());
    assert_eq!(choice.as_deref(), Some("libretranslate"));
    assert_eq!(state.active_provider_id.as_deref(), Some("libretranslate"));
    assert_eq!(state.pair.source, SourceLanguageSelection::Auto);
    assert_eq!(state.pair.target.as_deref(), Some("es"));
    assert_eq!(state.target_history, provider_ids(&["de"]));
    assert_eq!(
        state.enabled_provider_ids,
        provider_ids(&["google", "libretranslate"])
    );
    assert_eq!(state.debounce_ms, 600.0);
}

#[test]
fn a_reset_with_nothing_enabled_starts_without_a_choice() {
    let mut state = state_with_window_selection();
    let choice = apply_start_state(&mut state, &empty_providers_snapshot());
    assert_eq!(choice, None);
    assert_eq!(state.active_provider_id, None);
    assert_eq!(state.target_history, Vec::<String>::new());
}

#[test]
fn an_unknown_saved_provider_still_starts_on_the_first_enabled() {
    let mut state = UiState::initial();
    state.descriptors = vec![descriptor("google"), descriptor("libretranslate")];
    let saved = snapshot(
        selection(Some("ghost"), Some("de")),
        ProvidersFile {
            google: GoogleSettings {
                enabled: false,
                ..GoogleSettings::default()
            },
            libretranslate: LibreSettings {
                enabled: true,
                ..LibreSettings::default()
            },
        },
    );
    let choice = apply_start_state(&mut state, &saved);
    assert_eq!(choice.as_deref(), Some("libretranslate"));
    assert_eq!(state.active_provider_id, None);
}

#[test]
fn a_theme_only_save_never_touches_provider_state() {
    let mut state = state_with_window_selection();
    let mut saved = base_snapshot();
    saved.app.theme = Theme::Dark;
    adopt_saved_state(&mut state, &saved);
    assert_eq!(
        state.enabled_provider_ids,
        provider_ids(&["google", "libretranslate"])
    );
}

#[test]
fn an_answer_from_an_older_switch_is_stale_and_a_current_one_is_not() {
    assert!(!switch_is_stale(3, 3));
    assert!(switch_is_stale(4, 3));
    assert!(switch_is_stale(3, 4));
}

#[test]
fn a_waiting_save_for_the_switching_provider_recounts_once_after_the_switch_lands() {
    let mut waiting = RememberedSave::default();
    waiting.remember(&SavedChange::Provider("libretranslate".to_owned()));
    assert_eq!(
        waiting.fired_after_settle("libretranslate", Some("libretranslate")),
        Some(SavedChange::Provider("libretranslate".to_owned()))
    );
    assert_eq!(
        waiting.fired_after_settle("libretranslate", Some("libretranslate")),
        None
    );
}

#[test]
fn a_waiting_save_for_the_switching_provider_recounts_also_after_that_switch_fails() {
    let mut waiting = RememberedSave::default();
    waiting.remember(&SavedChange::Secret("libretranslate".to_owned()));
    assert_eq!(
        waiting.fired_after_settle("libretranslate", Some("google")),
        Some(SavedChange::Secret("libretranslate".to_owned()))
    );
}

#[test]
fn a_waiting_key_for_the_active_provider_recounts_only_after_a_switch_fails_it_still_active() {
    let mut after_failure = RememberedSave::default();
    after_failure.remember(&SavedChange::Secret("google".to_owned()));
    assert_eq!(
        after_failure.fired_after_settle("libretranslate", Some("google")),
        Some(SavedChange::Secret("google".to_owned()))
    );
    let mut after_success = RememberedSave::default();
    after_success.remember(&SavedChange::Secret("google".to_owned()));
    assert_eq!(
        after_success.fired_after_settle("libretranslate", Some("libretranslate")),
        None
    );
}

#[test]
fn a_waiting_save_for_a_third_provider_never_recounts_after_a_settled_switch() {
    let mut waiting = RememberedSave::default();
    waiting.remember(&SavedChange::Provider("ghost".to_owned()));
    assert_eq!(
        waiting.fired_after_settle("libretranslate", Some("google")),
        None
    );
}

#[test]
fn a_user_pick_drops_a_save_that_was_waiting_for_the_switch_it_supersedes() {
    let mut waiting = RememberedSave::default();
    waiting.remember(&SavedChange::Provider("libretranslate".to_owned()));
    waiting.forget();
    assert_eq!(waiting.fired_after_settle("ghost", Some("ghost")), None);
}

#[test]
fn the_latest_waiting_save_wins_over_the_earlier_one() {
    let mut waiting = RememberedSave::default();
    waiting.remember(&SavedChange::Secret("libretranslate".to_owned()));
    waiting.remember(&SavedChange::Secret("google".to_owned()));
    assert_eq!(
        waiting.fired_after_settle("libretranslate", Some("google")),
        Some(SavedChange::Secret("google".to_owned()))
    );
}
