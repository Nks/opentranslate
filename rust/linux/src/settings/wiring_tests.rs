use std::cell::Cell;

use super::{history_state_set, provider_spin_changed, provider_switch_state_set};
use crate::settings::flow::rounded_milliseconds;
use crate::settings::ports::{FakePort, OutcomeQueue};
use crate::settings::test_support::{google_descriptor, harness, saved_snapshot};
use opentranslate_core::types::providers::ProviderValue;

#[test]
fn the_history_switch_handler_saves_nothing_while_render_syncs_the_widget() {
    let port = FakePort {
        update_outcomes: OutcomeQueue::new(vec![Ok(saved_snapshot())]),
        ..FakePort::default()
    };
    let harness = harness(port);
    let syncing = Cell::new(true);
    assert!(history_state_set(&syncing, &harness.session, true).is_proceed());
    assert!(harness.port.update_patches.borrow().is_empty());
    syncing.set(false);
    assert!(history_state_set(&syncing, &harness.session, true).is_proceed());
    let patches = harness.port.update_patches.borrow();
    let app = patches[0].app.as_ref().expect("app patch");
    assert_eq!(app.history_enabled, Some(true));
}

#[test]
fn the_provider_switch_handler_saves_nothing_while_render_syncs_the_widget() {
    let port = FakePort {
        descriptors: vec![google_descriptor()],
        update_outcomes: OutcomeQueue::new(vec![Ok(saved_snapshot())]),
        ..FakePort::default()
    };
    let harness = harness(port);
    let syncing = Cell::new(true);
    assert!(
        provider_switch_state_set(&syncing, &harness.session, "google", "enabled", true)
            .is_proceed()
    );
    assert!(harness.port.update_patches.borrow().is_empty());
    syncing.set(false);
    assert!(
        provider_switch_state_set(&syncing, &harness.session, "google", "enabled", false)
            .is_proceed()
    );
    let patches = harness.port.update_patches.borrow();
    let google = patches[0]
        .providers
        .get("google")
        .expect("google providers slice");
    assert_eq!(google.values["enabled"], ProviderValue::from(false));
}

#[test]
fn the_provider_spin_handler_sends_whole_milliseconds() {
    let port = FakePort {
        descriptors: vec![google_descriptor()],
        update_outcomes: OutcomeQueue::new(vec![Ok(saved_snapshot())]),
        ..FakePort::default()
    };
    let harness = harness(port);
    let syncing = Cell::new(true);
    provider_spin_changed(
        &syncing,
        &harness.session,
        "google",
        "requestTimeoutMs",
        20_000.0,
    );
    assert!(harness.port.update_patches.borrow().is_empty());
    syncing.set(false);
    provider_spin_changed(
        &syncing,
        &harness.session,
        "google",
        "requestTimeoutMs",
        20_000.0,
    );
    let patches = harness.port.update_patches.borrow();
    let google = patches[0]
        .providers
        .get("google")
        .expect("google providers slice");
    assert_eq!(
        google.values["requestTimeoutMs"],
        ProviderValue::Number { value: 20_000 }
    );
}

#[test]
fn the_rounding_helper_lands_widget_values_on_whole_milliseconds() {
    assert_eq!(rounded_milliseconds(20_000.6), 20_001);
    assert_eq!(rounded_milliseconds(20_000.4), 20_000);
    assert_eq!(rounded_milliseconds(0.4), 0);
    assert_eq!(rounded_milliseconds(f64::from(u32::MAX) + 1.0), u32::MAX);
}
