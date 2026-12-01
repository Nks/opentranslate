use crate::settings::ports::{FakePort, OutcomeQueue};
use crate::settings::test_support::{
    app_error, google_descriptor, harness, libretranslate_descriptor, saved_snapshot,
    secret_test_response, snapshot_with_active, unknown_error, write_block_error,
};
use opentranslate_core::types::settings::Theme;
use serde_json::Value;

#[test]
fn load_populates_state_and_probes_presence_only_for_providers_with_secrets() {
    let port = FakePort {
        descriptors: vec![google_descriptor(), libretranslate_descriptor()],
        get_outcome: OutcomeQueue::new(vec![Ok(snapshot_with_active(Some("google")))]),
        secret_test_outcomes: OutcomeQueue::new(vec![
            Ok(secret_test_response(true)),
            Ok(secret_test_response(false)),
        ]),
        ..FakePort::default()
    };
    let harness = harness(port);
    harness.session.load();
    let state = harness.state.borrow();
    assert!(state.loaded);
    assert_eq!(state.descriptors.len(), 2);
    assert!(state.secret_presence["google"]);
    assert!(!state.secret_presence["libretranslate"]);
    assert_eq!(
        harness.port.secret_test_requests.borrow().as_slice(),
        ["google".to_owned(), "libretranslate".to_owned()]
    );
    let events = harness.host.take();
    assert_eq!(events.iter().filter(|event| *event == "render").count(), 3);
}

#[test]
fn a_failed_presence_probe_renders_nothing_extra() {
    let port = FakePort {
        descriptors: vec![google_descriptor()],
        get_outcome: OutcomeQueue::new(vec![Ok(saved_snapshot())]),
        secret_test_outcomes: OutcomeQueue::new(vec![Err(unknown_error("probe down"))]),
        ..FakePort::default()
    };
    let harness = harness(port);
    harness.session.load();
    let events = harness.host.take();
    assert_eq!(events.iter().filter(|event| *event == "render").count(), 1);
    assert!(!harness.host.has_failure());
}

#[test]
fn load_failure_toasts_and_probe_failures_are_swallowed() {
    let failing_port = FakePort {
        descriptors: vec![google_descriptor()],
        get_outcome: OutcomeQueue::new(vec![Err(unknown_error("unreadable"))]),
        ..FakePort::default()
    };
    let failing = harness(failing_port);
    failing.session.load();
    assert!(failing.host.has_failure());

    let quiet_port = FakePort {
        descriptors: vec![google_descriptor()],
        get_outcome: OutcomeQueue::new(vec![Ok(saved_snapshot())]),
        secret_test_outcomes: OutcomeQueue::new(vec![Err(unknown_error("probe down"))]),
        ..FakePort::default()
    };
    let quiet = harness(quiet_port);
    quiet.session.load();
    assert!(!quiet.host.has_failure());
}

#[test]
fn theme_save_patches_only_the_theme_key_and_leaves_the_main_window_alone() {
    let port = FakePort {
        update_outcomes: OutcomeQueue::new(vec![Ok(saved_snapshot())]),
        ..FakePort::default()
    };
    let harness = harness(port);
    harness.session.change_theme(Theme::Dark);
    let patches = harness.port.update_patches.borrow();
    let Value::Object(app) = patches[0].app.as_ref().expect("app patch") else {
        panic!("app slice object");
    };
    assert_eq!(app.len(), 1);
    assert_eq!(app["theme"], "dark");
    assert!(!app.contains_key("activeProvider"));
    assert!(!app.contains_key("debounceMs"));
    assert!(!app.contains_key("shortcuts"));
    let events = harness.host.take();
    assert!(events.contains(&"saved".to_owned()));
    assert!(!events.contains(&"reload".to_owned()));
}

#[test]
fn a_main_window_selection_survives_because_settings_never_rewrite_it() {
    let port = FakePort {
        get_outcome: OutcomeQueue::new(vec![Ok(snapshot_with_active(Some("google")))]),
        update_outcomes: OutcomeQueue::new(vec![Ok(snapshot_with_active(Some("google")))]),
        ..FakePort::default()
    };
    let harness = harness(port);
    harness.session.load();
    let _ignored = harness.host.take();
    harness.session.change_debounce(600.0);
    harness.session.change_history_enabled(false);
    let patches = harness.port.update_patches.borrow();
    let touched = patches
        .iter()
        .flat_map(|patch| {
            patch
                .app
                .as_ref()
                .and_then(Value::as_object)
                .into_iter()
                .flat_map(serde_json::Map::keys)
                .cloned()
        })
        .collect::<Vec<String>>();
    assert_eq!(touched, ["debounceMs", "historyEnabled"]);
    assert!(
        !touched
            .iter()
            .any(|key| key == "activeProvider" || key == "targetHistory")
    );
}

#[test]
fn debounce_save_asks_the_main_window_to_reload() {
    let port = FakePort {
        update_outcomes: OutcomeQueue::new(vec![Ok(saved_snapshot())]),
        ..FakePort::default()
    };
    let harness = harness(port);
    harness.session.change_debounce(600.0);
    let patches = harness.port.update_patches.borrow();
    let Value::Object(app) = patches[0].app.as_ref().expect("app patch") else {
        panic!("app slice object");
    };
    assert_eq!(app.len(), 1);
    assert_eq!(app["debounceMs"], 600);
    assert!(harness.host.take().contains(&"reload".to_owned()));
}

#[test]
fn history_and_retention_save_their_keys_without_a_main_reload() {
    let port = FakePort {
        update_outcomes: OutcomeQueue::new(vec![Ok(saved_snapshot()), Ok(saved_snapshot())]),
        ..FakePort::default()
    };
    let harness = harness(port);
    harness.session.change_history_enabled(false);
    harness
        .session
        .change_retention(opentranslate_core::types::settings::HistoryRetentionMode::Last30Days);
    let patches = harness.port.update_patches.borrow();
    let Value::Object(first) = patches[0].app.as_ref().expect("app patch") else {
        panic!("app slice object");
    };
    assert_eq!(first.len(), 1);
    assert_eq!(first["historyEnabled"], false);
    let Value::Object(second) = patches[1].app.as_ref().expect("app patch") else {
        panic!("app slice object");
    };
    assert_eq!(second.len(), 1);
    assert_eq!(
        second["historyRetentionMode"],
        serde_json::to_value(opentranslate_core::types::settings::HistoryRetentionMode::Last30Days)
            .expect("retention serializes")
    );
    let events = harness.host.take();
    assert_eq!(events.iter().filter(|event| *event == "saved").count(), 2);
    assert!(!events.contains(&"reload".to_owned()));
}

#[test]
fn a_save_failure_keeps_the_header_error_until_the_next_save_succeeds() {
    let port = FakePort {
        update_outcomes: OutcomeQueue::new(vec![Err(app_error("disk full")), Ok(saved_snapshot())]),
        ..FakePort::default()
    };
    let harness = harness(port);
    harness.session.change_theme(Theme::Light);
    assert_eq!(
        harness.state.borrow().save_error.as_deref(),
        Some("Error: disk full")
    );
    assert!(harness.host.has_failure());
    harness.session.change_theme(Theme::Dark);
    assert!(harness.state.borrow().save_error.is_none());
}

#[test]
fn write_block_note_persists_until_a_later_save_succeeds() {
    let port = FakePort {
        update_outcomes: OutcomeQueue::new(vec![Err(write_block_error()), Ok(saved_snapshot())]),
        ..FakePort::default()
    };
    let harness = harness(port);
    harness.session.change_theme(Theme::Light);
    assert_eq!(
        harness
            .state
            .borrow()
            .read_only_note
            .as_deref()
            .expect("note"),
        "Settings can't be saved: the settings file could not be read. /data/settings.json: PermissionDenied"
    );
    assert_eq!(harness.port.update_patches.borrow().len(), 1);
    harness.session.change_theme(Theme::Dark);
    assert!(harness.state.borrow().read_only_note.is_none());
    assert_eq!(harness.port.update_patches.borrow().len(), 2);
}
