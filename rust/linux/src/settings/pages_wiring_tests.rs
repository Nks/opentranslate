use std::cell::Cell;

use gtk::prelude::*;

use super::{
    consumed_recorder_key, set_recording_enabled, shortcuts_state_set, timeout_value_changed,
};
use crate::settings::copy;
use crate::settings::ports::{FakePort, OutcomeQueue};
use crate::settings::recorder::{RecorderKeyInput, RecorderModel, RecorderOutcome};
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

fn chord_input(name: &str, unicode: Option<char>, ctrl: bool) -> RecorderKeyInput {
    RecorderKeyInput {
        name: name.to_owned(),
        unicode,
        meta: false,
        ctrl,
        alt: false,
        shift: false,
    }
}

#[test]
fn the_window_shortcuts_blind_only_while_the_recorder_is_recording() {
    let quit_action = gtk::gio::SimpleAction::new("quit", None);
    let close_action = gtk::gio::SimpleAction::new("close", None);
    let mut recorder = RecorderModel::new(copy::PLATFORM_LINUX, "Ctrl+C+C");
    let sync = |recorder: &RecorderModel| {
        set_recording_enabled(
            recorder.is_recording(),
            Some(&quit_action),
            Some(&close_action),
        );
    };

    sync(&recorder);
    assert!(quit_action.is_enabled());
    assert!(close_action.is_enabled());

    recorder.toggle();
    sync(&recorder);
    assert!(!quit_action.is_enabled());
    assert!(!close_action.is_enabled());
    let committed = recorder.handle_key(&chord_input("w", Some('w'), true));
    assert_eq!(committed, RecorderOutcome::Committed("Ctrl+W+W".to_owned()));
    sync(&recorder);
    assert!(quit_action.is_enabled());
    assert!(close_action.is_enabled());

    recorder.toggle();
    sync(&recorder);
    assert!(!quit_action.is_enabled());
    let committed = recorder.handle_key(&chord_input("q", Some('q'), true));
    assert_eq!(committed, RecorderOutcome::Committed("Ctrl+Q+Q".to_owned()));
    sync(&recorder);
    assert!(quit_action.is_enabled());
    assert!(close_action.is_enabled());

    recorder.toggle();
    sync(&recorder);
    assert!(!quit_action.is_enabled());
    let cancelled = recorder.handle_key(&chord_input("Escape", None, false));
    assert_eq!(cancelled, RecorderOutcome::Cancelled);
    sync(&recorder);
    assert!(quit_action.is_enabled());
    assert!(close_action.is_enabled());

    recorder.toggle();
    sync(&recorder);
    let rejected = recorder.handle_key(&chord_input("g", Some('g'), false));
    assert!(matches!(rejected, RecorderOutcome::Error(_)));
    sync(&recorder);
    assert!(!quit_action.is_enabled());
    assert!(!close_action.is_enabled());
    let cancelled = recorder.handle_key(&chord_input("Escape", None, false));
    assert_eq!(cancelled, RecorderOutcome::Cancelled);
    sync(&recorder);
    assert!(quit_action.is_enabled());
    assert!(close_action.is_enabled());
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
