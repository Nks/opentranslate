use std::cell::Cell;

use serde_json::json;

use super::{shortcuts_state_set, timeout_value_changed};
use crate::settings::ports::{FakePort, OutcomeQueue};
use crate::settings::test_support::{harness, saved_snapshot};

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
    let shortcuts = patches[0].app.as_ref().expect("app patch");
    assert_eq!(shortcuts["shortcuts"]["quickTranslateEnabled"], json!(true));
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
    let advanced = patches[0].app.as_ref().expect("app patch");
    assert_eq!(advanced["advanced"]["requestTimeoutMs"], json!(25000));
}
