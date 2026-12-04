use std::cell::Cell;

use super::{consumed_recorder_key, shortcuts_state_set, timeout_value_changed};
use crate::settings::ports::{FakePort, OutcomeQueue};
use crate::settings::recorder::RecorderOutcome;
use crate::settings::test_support::{harness, saved_snapshot};

#[test]
fn the_recorder_swallows_only_the_keys_its_recording_consumed() {
    assert!(!consumed_recorder_key(&RecorderOutcome::Ignored));
    assert!(consumed_recorder_key(&RecorderOutcome::Cancelled));
    assert!(consumed_recorder_key(&RecorderOutcome::Error(
        "the chord needs a modifier".to_owned()
    )));
    assert!(consumed_recorder_key(&RecorderOutcome::Committed(
        "Ctrl+W+W".to_owned()
    )));
}

#[test]
fn the_enabled_switch_handler_saves_nothing_while_render_syncs_the_widget() {
    let port = FakePort {
        update_outcomes: OutcomeQueue::new(vec![Ok(saved_snapshot())]),
        ..FakePort::default()
    };
    let harness = harness(port);
    let syncing = Cell::new(true);
    assert!(shortcuts_state_set(&syncing, &harness.session, true).is_proceed());
    assert!(harness.port.update_patches.borrow().is_empty());
    syncing.set(false);
    assert!(shortcuts_state_set(&syncing, &harness.session, true).is_proceed());
    let patches = harness.port.update_patches.borrow();
    let app = patches[0].app.as_ref().expect("app patch");
    let shortcuts = app.shortcuts.as_ref().expect("shortcuts patch");
    assert_eq!(shortcuts.quick_translate_enabled, Some(true));
}

#[test]
fn the_timeout_handler_saves_nothing_while_render_syncs_the_widget() {
    let port = FakePort {
        update_outcomes: OutcomeQueue::new(vec![Ok(saved_snapshot())]),
        ..FakePort::default()
    };
    let harness = harness(port);
    let syncing = Cell::new(true);
    timeout_value_changed(&syncing, &harness.session, 25_000.0);
    assert!(harness.port.update_patches.borrow().is_empty());
    syncing.set(false);
    timeout_value_changed(&syncing, &harness.session, 25_000.0);
    let patches = harness.port.update_patches.borrow();
    let app = patches[0].app.as_ref().expect("app patch");
    let advanced = app.advanced.as_ref().expect("advanced patch");
    assert_eq!(advanced.request_timeout_ms, Some(25_000));
}
