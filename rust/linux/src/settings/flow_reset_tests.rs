use std::cell::Cell;
use std::rc::Rc;

use crate::settings::copy;
use crate::settings::ports::{FakePort, OutcomeQueue};
use crate::settings::test_support::{harness, saved_snapshot, unknown_error, write_block_error};
use opentranslate_core::types::settings::Theme;
use serde_json::Value;

fn app_keys(patch: &Value) -> Vec<String> {
    patch
        .as_object()
        .map_or_else(Vec::new, |map| map.keys().cloned().collect())
}

#[test]
fn a_successful_reset_adopts_the_snapshot_posts_it_and_drops_refused_keys() {
    let port = FakePort {
        reset_outcomes: OutcomeQueue::new(vec![Ok(saved_snapshot())]),
        update_outcomes: OutcomeQueue::new(vec![Err(write_block_error()), Ok(saved_snapshot())]),
        ..FakePort::default()
    };
    let harness = harness(port);
    harness.session.change_theme(Theme::Light);
    let done = Rc::new(Cell::new(false));
    let done_done = Rc::clone(&done);
    harness
        .session
        .reset_settings(move |success| done_done.set(success));
    assert!(done.get());
    assert_eq!(*harness.port.reset_calls.borrow(), 1);
    let events = harness.host.take();
    assert!(events.contains(&format!("toast:{}", copy::RESET_SUCCESS_TOAST)));
    assert!(events.contains(&"settings-saved:reset".to_owned()));
    assert_eq!(harness.host.applied_snapshots.borrow().len(), 1);
    assert_eq!(harness.state.borrow().app.theme, Theme::System);
    harness.session.change_history_enabled(false);
    let patches = harness.port.update_patches.borrow();
    assert_eq!(
        app_keys(patches[1].app.as_ref().expect("app patch")),
        ["historyEnabled".to_owned()]
    );
    assert!(harness.state.borrow().read_only_note.is_none());
}

#[test]
fn a_failed_reset_reports_the_core_message_and_stays_open() {
    let port = FakePort {
        reset_outcomes: OutcomeQueue::new(vec![Err(unknown_error("disk gone"))]),
        ..FakePort::default()
    };
    let harness = harness(port);
    let done = Rc::new(Cell::new(true));
    let done_done = Rc::clone(&done);
    harness
        .session
        .reset_settings(move |success| done_done.set(success));
    assert!(!done.get());
    let events = harness.host.take();
    assert!(
        events
            .iter()
            .any(|event| event.starts_with("failure:") && event.contains("disk gone"))
    );
    assert!(!harness.state.borrow().loaded);
}
