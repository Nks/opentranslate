use std::cell::Cell;
use std::rc::Rc;

use crate::settings::copy;
use crate::settings::ports::{FakePort, OutcomeQueue, SettingsPort};
use crate::settings::test_support::{
    HeldUpdatePort, app_error, google_descriptor, harness, saved_snapshot, session_with_port,
    snapshot_with_active, string, unknown_error, write_block_error,
};
use opentranslate_core::types::settings::{SettingsPatch, Theme};
use serde_json::{Map, Value};

fn app_keys(patch: &serde_json::Value) -> Vec<String> {
    patch
        .as_object()
        .map(Map::keys)
        .into_iter()
        .flatten()
        .cloned()
        .collect()
}

fn object_at<'a>(root: &'a Value, path: &[&str]) -> Option<&'a Map<String, Value>> {
    let mut current = root;
    for segment in path {
        current = current.get(*segment)?;
    }
    current.as_object()
}

fn taken_keys(patches: &[SettingsPatch]) -> Vec<String> {
    patches
        .iter()
        .flat_map(|patch| {
            patch
                .app
                .as_ref()
                .and_then(Value::as_object)
                .into_iter()
                .flat_map(Map::keys)
                .cloned()
        })
        .collect()
}

#[test]
fn a_refused_key_rides_the_next_app_save() {
    let port = FakePort {
        update_outcomes: OutcomeQueue::new(vec![
            Err(write_block_error()),
            Ok(saved_snapshot()),
            Ok(saved_snapshot()),
        ]),
        ..FakePort::default()
    };
    let harness = harness(port);
    harness.session.change_theme(Theme::Light);
    harness.session.change_debounce(600.0);
    let carried = {
        let patches = harness.port.update_patches.borrow();
        app_keys(patches[1].app.as_ref().expect("app patch"))
    };
    assert!(carried.contains(&"theme".to_owned()));
    assert!(carried.contains(&"debounceMs".to_owned()));
    harness.session.change_history_enabled(false);
    let third = {
        let patches = harness.port.update_patches.borrow();
        app_keys(patches[2].app.as_ref().expect("app patch"))
    };
    assert_eq!(third, ["historyEnabled".to_owned()]);
}

#[test]
fn a_refused_provider_field_rides_the_next_app_save() {
    let port = FakePort {
        descriptors: vec![google_descriptor()],
        update_outcomes: OutcomeQueue::new(vec![Err(write_block_error()), Ok(saved_snapshot())]),
        ..FakePort::default()
    };
    let harness = harness(port);
    harness
        .session
        .change_provider_field("google", "projectId", &string("proj"));
    harness.session.change_theme(Theme::Dark);
    let patches = harness.port.update_patches.borrow();
    let carried = object_at(
        patches[1].providers.as_ref().expect("providers"),
        &["google"],
    )
    .expect("google slice");
    assert_eq!(carried["projectId"], "proj");
    let carried_app = patches[1].app.as_ref().expect("no app part");
    assert_eq!(app_keys(carried_app), ["theme".to_owned()]);
}

#[test]
fn a_refused_app_key_rides_the_next_provider_save() {
    let port = FakePort {
        update_outcomes: OutcomeQueue::new(vec![Err(write_block_error()), Ok(saved_snapshot())]),
        ..FakePort::default()
    };
    let harness = harness(port);
    harness.session.change_theme(Theme::Light);
    harness
        .session
        .change_provider_field("libretranslate", "endpoint", &string("https://x"));
    let patches = harness.port.update_patches.borrow();
    let fields = object_at(
        patches[1].providers.as_ref().expect("providers"),
        &["libretranslate"],
    )
    .expect("slice");
    assert_eq!(fields["endpoint"], "https://x");
    assert_eq!(
        app_keys(patches[1].app.as_ref().expect("app patch")),
        ["theme".to_owned()]
    );
}

#[test]
fn saves_completing_out_of_order_still_keep_the_refused_key() {
    let port = Rc::new(HeldUpdatePort::default());
    let (session, state, host) = session_with_port(Rc::clone(&port) as Rc<dyn SettingsPort>);
    session.change_theme(Theme::Light);
    session.change_debounce(600.0);
    {
        let mut held = port.held_updates.borrow_mut();
        let second = held.remove(1);
        second(Ok(saved_snapshot()));
        let first = held.remove(0);
        first(Err(write_block_error()));
    }
    let _events = host.take();
    session.change_history_enabled(false);
    let third_done = port
        .held_updates
        .borrow_mut()
        .pop()
        .expect("third held update");
    third_done(Ok(saved_snapshot()));
    assert!(state.borrow().read_only_note.is_none());
    let patches = port.inner.update_patches.borrow();
    let third_keys = app_keys(patches[2].app.as_ref().expect("app patch"));
    assert!(third_keys.contains(&"theme".to_owned()));
    assert!(third_keys.contains(&"historyEnabled".to_owned()));
}

#[test]
fn a_fresh_load_drops_the_refused_keys() {
    let port = FakePort {
        get_outcome: OutcomeQueue::new(vec![Ok(saved_snapshot())]),
        update_outcomes: OutcomeQueue::new(vec![Err(write_block_error()), Ok(saved_snapshot())]),
        ..FakePort::default()
    };
    let harness = harness(port);
    harness.session.change_theme(Theme::Light);
    harness.session.load();
    harness.session.change_history_enabled(false);
    let patches = harness.port.update_patches.borrow();
    assert_eq!(
        app_keys(patches[1].app.as_ref().expect("app patch")),
        ["historyEnabled".to_owned()]
    );
}

#[test]
fn a_plain_failure_does_not_reattach_on_the_next_save() {
    let port = FakePort {
        update_outcomes: OutcomeQueue::new(vec![Err(app_error("disk full")), Ok(saved_snapshot())]),
        ..FakePort::default()
    };
    let harness = harness(port);
    harness.session.change_theme(Theme::Light);
    harness.session.change_debounce(600.0);
    assert!(harness.state.borrow().read_only_note.is_none());
    let patches = harness.port.update_patches.borrow();
    assert_eq!(
        taken_keys(&patches),
        ["theme".to_owned(), "debounceMs".to_owned()]
    );
}

#[test]
fn shortcut_edits_patch_only_the_shortcuts_key() {
    let port = FakePort {
        get_outcome: OutcomeQueue::new(vec![Ok(snapshot_with_active(Some("google")))]),
        update_outcomes: OutcomeQueue::new(vec![Ok(saved_snapshot()), Ok(saved_snapshot())]),
        ..FakePort::default()
    };
    let harness = harness(port);
    harness.session.load();
    let _events = harness.host.take();
    harness.session.change_shortcut("Ctrl+K+K");
    harness.session.change_shortcut_enabled(false);
    let patches = harness.port.update_patches.borrow();
    assert_eq!(
        app_keys(patches[0].app.as_ref().expect("app patch")),
        ["shortcuts".to_owned()]
    );
    let shortcuts = object_at(patches[0].app.as_ref().expect("app patch"), &["shortcuts"])
        .expect("shortcuts object");
    assert_eq!(shortcuts["quickTranslate"], "Ctrl+K+K");
    assert_eq!(shortcuts["openMain"], "CommandOrControl+Shift+T");
    assert_eq!(shortcuts["quickTranslateEnabled"], true);
    let second = object_at(patches[1].app.as_ref().expect("app patch"), &["shortcuts"])
        .expect("shortcuts object");
    assert_eq!(second["quickTranslateEnabled"], false);
    assert_eq!(second["quickTranslate"], "Ctrl+K+K");
    let events = harness.host.take();
    assert!(!events.contains(&"reload".to_owned()));
}

#[test]
fn an_empty_shortcut_is_refused_and_never_saved() {
    let port = FakePort::default();
    let harness = harness(port);
    harness.session.change_shortcut("");
    assert!(harness.port.update_patches.borrow().is_empty());
    let events = harness.host.take();
    assert!(
        events
            .iter()
            .any(|event| event == &format!("failure:{}", copy::SHORTCUT_EMPTY))
    );
}

#[test]
fn a_timeout_edit_patches_only_the_advanced_key() {
    let port = FakePort {
        update_outcomes: OutcomeQueue::new(vec![Ok(saved_snapshot())]),
        ..FakePort::default()
    };
    let harness = harness(port);
    harness.session.change_timeout(20_000.0);
    let patches = harness.port.update_patches.borrow();
    assert_eq!(
        app_keys(patches[0].app.as_ref().expect("app patch")),
        ["advanced".to_owned()]
    );
    let advanced = object_at(patches[0].app.as_ref().expect("app patch"), &["advanced"])
        .expect("advanced object");
    assert_eq!(advanced["requestTimeoutMs"], 20_000);
}

#[test]
fn a_successful_reset_toasts_reloads_and_drops_refused_keys() {
    let port = FakePort {
        get_outcome: OutcomeQueue::new(vec![Ok(saved_snapshot())]),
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
