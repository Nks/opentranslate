use std::cell::Cell;

use serde_json::json;

use super::{history_state_set, provider_switch_state_set};
use crate::settings::ports::{FakePort, OutcomeQueue};
use crate::settings::test_support::{google_descriptor, harness, saved_snapshot};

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
    assert_eq!(app["historyEnabled"], json!(true));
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
    let providers = patches[0].providers.as_ref().expect("providers patch");
    assert_eq!(providers["google"]["enabled"], json!(false));
}
