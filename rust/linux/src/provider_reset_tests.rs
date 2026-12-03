use super::apply_reset_state;
use super::fixtures::{base_snapshot, choice, empty_providers_snapshot, state_mid_switch};
use crate::provider_switch::RememberedSave;
use crate::settings::SavedChange;

#[test]
fn a_reset_with_nothing_left_enabled_clears_the_provider_session_and_ends_loading() {
    let mut state = state_mid_switch();
    let choice = apply_reset_state(&mut state, &empty_providers_snapshot());
    assert_eq!(choice, None);
    assert!(!state.provider_loading);
    assert!(state.languages.is_empty());
    assert!(state.capabilities.is_none());
    assert_eq!(state.banner_error, None);
    assert_eq!(state.active_provider_id, None);
}

#[test]
fn a_reset_ends_loading_and_returns_what_start_would_choose() {
    let mut state = state_mid_switch();
    let choice = apply_reset_state(&mut state, &base_snapshot());
    assert_eq!(choice.as_deref(), Some("libretranslate"));
    assert!(!state.provider_loading);
    assert_eq!(state.active_provider_id.as_deref(), Some("libretranslate"));
}

#[test]
fn a_reset_drops_a_save_that_was_waiting_on_the_switch_it_supersedes() {
    let mut waiting = RememberedSave::default();
    waiting.remember(&SavedChange::Secret("google".to_owned()));
    waiting.forget();
    assert_eq!(
        waiting.fired_after_settle("google", Some("libretranslate")),
        None
    );
}

#[test]
fn a_key_typed_while_another_provider_switches_starts_no_secret_switch() {
    assert_eq!(
        choice(
            Some("libretranslate"),
            &["google", "libretranslate"],
            &SavedChange::Secret("google".to_owned())
        ),
        None
    );
}

#[test]
fn a_key_typed_while_its_own_provider_switches_recounts_after_the_switch_lands() {
    let while_in_flight = choice(
        Some("libretranslate"),
        &["google", "libretranslate"],
        &SavedChange::Secret("libretranslate".to_owned()),
    );
    assert_eq!(while_in_flight.as_deref(), Some("libretranslate"));
    let after_the_user_picked_another = choice(
        Some("google"),
        &["google", "libretranslate"],
        &SavedChange::Secret("libretranslate".to_owned()),
    );
    assert_eq!(after_the_user_picked_another, None);
}
