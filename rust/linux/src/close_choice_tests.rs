use std::rc::Rc;
use std::sync::Arc;

use opentranslate_core::CloseDecision;

use super::tests::{FakeActions, FakeSource, active_tray_state, coordinator};
use super::{CloseChoice, CloseRequest};

#[test]
fn remembered_hide_choice_persists_hide_then_hides() {
    let source = FakeSource::new(CloseDecision::Ask);
    let actions = FakeActions::new();
    let (coordinator, _quitting) = coordinator(Arc::clone(&source), active_tray_state(), &actions);
    let _ignored = coordinator.handle_close_request();
    let callback = actions.callback.borrow_mut().take();
    if let Some(mut callback) = callback {
        callback(CloseChoice::Hide, true);
    }
    assert_eq!(
        actions.recorded(),
        vec![
            "present".to_owned(),
            "persist:hide".to_owned(),
            "hide".to_owned()
        ]
    );
}

#[test]
fn remembered_quit_choice_waits_for_the_write_before_quitting() {
    let source = FakeSource::new(CloseDecision::Ask);
    let actions = FakeActions::new();
    let (coordinator, quitting) = coordinator(Arc::clone(&source), active_tray_state(), &actions);
    let _ignored = coordinator.handle_close_request();
    let callback = actions.callback.borrow_mut().take();
    if let Some(mut callback) = callback {
        callback(CloseChoice::Quit, true);
    }
    assert_eq!(
        actions.recorded(),
        vec!["present".to_owned(), "persist:quit".to_owned()],
        "the quit waits for the settings write instead of quitting at once"
    );
    assert!(
        !quitting.load(std::sync::atomic::Ordering::SeqCst),
        "the app is not marked quitting while the write is outstanding"
    );
    actions.release_write();
    assert_eq!(
        actions.recorded(),
        vec![
            "present".to_owned(),
            "persist:quit".to_owned(),
            "quit".to_owned()
        ]
    );
    assert!(quitting.load(std::sync::atomic::Ordering::SeqCst));
    source
        .seen
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clear();
    assert_eq!(coordinator.handle_close_request(), CloseRequest::Proceed);
    assert_eq!(
        *source
            .seen
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
        vec![(true, true)]
    );
}

#[test]
fn quit_choice_without_remember_quits_at_once() {
    let source = FakeSource::new(CloseDecision::Ask);
    let actions = FakeActions::new();
    let (coordinator, _quitting) = coordinator(Arc::clone(&source), active_tray_state(), &actions);
    let _ignored = coordinator.handle_close_request();
    coordinator.respond_close_choice(CloseChoice::Quit, false);
    assert_eq!(
        actions.recorded(),
        vec!["present".to_owned(), "quit".to_owned()],
        "a plain quit does not wait on any write"
    );
    assert!(
        actions.settled.borrow().is_none(),
        "no settings write was submitted without remember"
    );
}

#[test]
fn hide_choice_without_remember_persists_nothing() {
    let source = FakeSource::new(CloseDecision::Ask);
    let actions = FakeActions::new();
    let (coordinator, _quitting) = coordinator(Arc::clone(&source), active_tray_state(), &actions);
    let _ignored = coordinator.handle_close_request();
    coordinator.respond_close_choice(CloseChoice::Hide, false);
    assert_eq!(
        actions.recorded(),
        vec!["present".to_owned(), "hide".to_owned()]
    );
}

#[test]
fn cancel_choice_persists_nothing_and_acts_on_nothing() {
    let source = FakeSource::new(CloseDecision::Ask);
    let actions = FakeActions::new();
    let (coordinator, _quitting) = coordinator(Arc::clone(&source), active_tray_state(), &actions);
    let _ignored = coordinator.handle_close_request();
    coordinator.respond_close_choice(CloseChoice::Cancel, true);
    assert_eq!(actions.recorded(), vec!["present".to_owned()]);
}

#[test]
fn respond_close_choice_keeps_the_coordinator_alive_through_a_quiet_quit() {
    let source = FakeSource::new(CloseDecision::Ask);
    let actions = FakeActions::new();
    let (coordinator, _quitting) = coordinator(Arc::clone(&source), active_tray_state(), &actions);
    let _ignored = coordinator.handle_close_request();
    let callback = actions.callback.borrow_mut().take();
    let coordinator_weak = Rc::downgrade(&coordinator);
    if let Some(mut callback) = callback {
        callback(CloseChoice::Quit, true);
    }
    drop(coordinator);
    assert!(
        coordinator_weak.upgrade().is_none(),
        "the settle continuation holds only a weak reference"
    );
    actions.release_write();
    assert_eq!(
        actions.recorded(),
        vec!["present".to_owned(), "persist:quit".to_owned()],
        "releasing the write after the coordinator is gone quits nothing"
    );
}
