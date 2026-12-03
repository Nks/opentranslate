use crate::settings::ports::{FakePort, OutcomeQueue};
use crate::settings::test_support::{
    app_error, google_descriptor, harness, libretranslate_descriptor, saved_snapshot,
    secret_test_response, snapshot_with_active, string, unknown_error, write_block_error,
};
use opentranslate_core::types::settings::Theme;
use serde_json::{Value, json};

fn settings_saved_event(kind: &str) -> String {
    format!("settings-saved:{kind}")
}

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
fn theme_save_patches_only_the_theme_key_and_reports_an_app_change() {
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
    assert!(events.contains(&settings_saved_event("app")));
    assert!(harness.port.check_requests.borrow().is_empty());
}

#[test]
fn a_save_answer_never_rewrites_the_form_the_user_is_editing() {
    let mut rolling_back = saved_snapshot();
    rolling_back.app.theme = Theme::System;
    rolling_back.providers.insert(
        "libretranslate".to_owned(),
        json!({ "enabled": false, "endpoint": "https://old" }),
    );
    let port = FakePort {
        update_outcomes: OutcomeQueue::new(vec![Ok(rolling_back.clone()), Ok(rolling_back)]),
        ..FakePort::default()
    };
    let harness = harness(port);
    harness.session.change_theme(Theme::Light);
    assert_eq!(harness.state.borrow().app.theme, Theme::Light);
    harness
        .session
        .change_provider_field("libretranslate", "endpoint", &string("https://mine"));
    let state = harness.state.borrow();
    assert_eq!(state.app.theme, Theme::Light);
    assert_eq!(state.slice("libretranslate")["endpoint"], "https://mine");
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
fn a_debounce_save_reports_an_app_change_carrying_the_saved_snapshot() {
    let mut applied = saved_snapshot();
    applied.app.debounce_ms = 600;
    let port = FakePort {
        update_outcomes: OutcomeQueue::new(vec![Ok(applied)]),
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
    drop(patches);
    let events = harness.host.take();
    assert!(events.contains(&settings_saved_event("app")));
    let snapshots = harness.host.applied_snapshots.borrow();
    assert_eq!(snapshots.len(), 1);
    assert_eq!(snapshots[0].app.debounce_ms, 600);
}

#[test]
fn history_and_retention_saves_report_app_changes_without_switching_anything() {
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
    assert_eq!(
        events
            .iter()
            .filter(|event| *event == &settings_saved_event("app"))
            .count(),
        2
    );
    assert!(harness.port.check_requests.borrow().is_empty());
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

#[test]
fn a_write_block_answer_reports_no_saved_change_to_the_main_window() {
    let port = FakePort {
        update_outcomes: OutcomeQueue::new(vec![Err(write_block_error())]),
        ..FakePort::default()
    };
    let harness = harness(port);
    harness.session.change_theme(Theme::Light);
    let events = harness.host.take();
    assert!(
        !events
            .iter()
            .any(|event| event.starts_with("settings-saved"))
    );
    assert!(!events.contains(&"saved".to_owned()));
}
