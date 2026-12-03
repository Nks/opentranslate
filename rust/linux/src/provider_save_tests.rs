use super::fixtures::effect;
use crate::controller::SwitchOrigin;
use crate::provider_switch::{SaveEffect, persists_selection};
use crate::settings::SavedChange;

#[test]
fn a_save_for_the_provider_in_flight_is_remembered_instead_of_superseding_the_switch() {
    let enabled = ["google", "libretranslate"];
    assert_eq!(
        effect(
            Some("google"),
            Some("libretranslate"),
            &enabled,
            &SavedChange::Provider("libretranslate".to_owned())
        ),
        SaveEffect::Remembered
    );
    assert_eq!(
        effect(
            Some("google"),
            Some("libretranslate"),
            &enabled,
            &SavedChange::Secret("libretranslate".to_owned())
        ),
        SaveEffect::Remembered
    );
}

#[test]
fn a_save_for_the_active_provider_while_another_provider_switches_is_remembered() {
    let enabled = ["google", "libretranslate"];
    assert_eq!(
        effect(
            Some("google"),
            Some("libretranslate"),
            &enabled,
            &SavedChange::Provider("google".to_owned())
        ),
        SaveEffect::Remembered
    );
    assert_eq!(
        effect(
            Some("google"),
            Some("libretranslate"),
            &enabled,
            &SavedChange::Secret("google".to_owned())
        ),
        SaveEffect::Remembered
    );
}

#[test]
fn a_save_for_nothing_counted_while_a_switch_is_in_flight_is_dropped() {
    let enabled = ["google", "libretranslate"];
    assert_eq!(
        effect(
            Some("google"),
            Some("libretranslate"),
            &enabled,
            &SavedChange::Provider("ghost".to_owned())
        ),
        SaveEffect::Ignored
    );
    assert_eq!(
        effect(
            None,
            Some("libretranslate"),
            &enabled,
            &SavedChange::Provider("google".to_owned())
        ),
        SaveEffect::Ignored
    );
    assert_eq!(
        effect(
            Some("google"),
            Some("libretranslate"),
            &enabled,
            &SavedChange::App
        ),
        SaveEffect::Ignored
    );
}

#[test]
fn with_no_switch_in_flight_a_save_starts_exactly_the_switch_the_old_choice_returned() {
    let enabled = ["google", "libretranslate"];
    assert_eq!(
        effect(
            Some("google"),
            None,
            &enabled,
            &SavedChange::Provider("google".to_owned())
        ),
        SaveEffect::Start("google".to_owned())
    );
    assert_eq!(
        effect(
            Some("google"),
            None,
            &enabled,
            &SavedChange::Provider("libretranslate".to_owned())
        ),
        SaveEffect::Ignored
    );
    assert_eq!(
        effect(None, None, &enabled, &SavedChange::App),
        SaveEffect::Start("google".to_owned())
    );
    assert_eq!(
        effect(None, None, &[], &SavedChange::Provider("google".to_owned())),
        SaveEffect::Ignored
    );
}

#[test]
fn only_a_save_switch_that_established_the_first_active_provider_persists_the_choice() {
    assert!(persists_selection(SwitchOrigin::Save, true, true));
    assert!(!persists_selection(SwitchOrigin::Save, true, false));
    assert!(!persists_selection(SwitchOrigin::Save, false, true));
    assert!(persists_selection(SwitchOrigin::User, false, false));
}
