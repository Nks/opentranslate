use crate::settings::ports::{FakePort, OutcomeQueue};
use crate::settings::test_support::{
    app_error, google_descriptor, harness, libretranslate_descriptor, saved_snapshot,
    secret_test_response, snapshot_with_active, write_block_error,
};
use opentranslate_core::types::providers::ProviderValue;
use opentranslate_core::types::settings::{HistoryRetentionMode, LibreSettings, Theme};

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
        secret_test_outcomes: OutcomeQueue::new(vec![Err(app_error("probe down"))]),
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
        get_outcome: OutcomeQueue::new(vec![Err(app_error("unreadable"))]),
        ..FakePort::default()
    };
    let failing = harness(failing_port);
    failing.session.load();
    assert!(failing.host.has_failure());

    let quiet_port = FakePort {
        descriptors: vec![google_descriptor()],
        get_outcome: OutcomeQueue::new(vec![Ok(saved_snapshot())]),
        secret_test_outcomes: OutcomeQueue::new(vec![Err(app_error("probe down"))]),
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
    let app = patches[0].app.as_ref().expect("app patch");
    assert_eq!(app.theme, Some(Theme::Dark));
    assert!(app.active_provider.is_none());
    assert!(app.debounce_ms.is_none());
    assert!(app.shortcuts.is_none());
    assert!(app.advanced.is_none());
    assert!(app.target_history.is_none());
    let events = harness.host.take();
    assert!(events.contains(&"saved".to_owned()));
    assert!(events.contains(&settings_saved_event("app")));
    assert!(harness.port.check_requests.borrow().is_empty());
}

#[test]
fn a_save_answer_never_rewrites_the_form_the_user_is_editing() {
    let mut rolling_back = saved_snapshot();
    rolling_back.app.theme = Theme::System;
    rolling_back.providers.libretranslate = LibreSettings {
        enabled: false,
        endpoint: "https://old".to_owned(),
        ..LibreSettings::default()
    };
    let port = FakePort {
        update_outcomes: OutcomeQueue::new(vec![Ok(rolling_back.clone()), Ok(rolling_back)]),
        ..FakePort::default()
    };
    let harness = harness(port);
    harness.session.change_theme(Theme::Light);
    assert_eq!(harness.state.borrow().app.theme, Theme::Light);
    harness.session.change_provider_field(
        "libretranslate",
        "endpoint",
        &ProviderValue::text("https://mine"),
    );
    let state = harness.state.borrow();
    assert_eq!(state.app.theme, Theme::Light);
    assert_eq!(
        state.slice("libretranslate")["endpoint"],
        ProviderValue::text("https://mine")
    );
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
        .filter_map(|patch| patch.app.as_ref())
        .flat_map(|app| {
            let mut keys: Vec<&str> = Vec::new();
            if app.theme.is_some() {
                keys.push("theme");
            }
            if app.debounce_ms.is_some() {
                keys.push("debounceMs");
            }
            if app.history_enabled.is_some() {
                keys.push("historyEnabled");
            }
            if app.history_retention_mode.is_some() {
                keys.push("historyRetentionMode");
            }
            if app.shortcuts.is_some() {
                keys.push("shortcuts");
            }
            if app.advanced.is_some() {
                keys.push("advanced");
            }
            if app.active_provider.is_some() {
                keys.push("activeProvider");
            }
            if app.target_history.is_some() {
                keys.push("targetHistory");
            }
            keys
        })
        .collect::<Vec<&str>>();
    assert_eq!(touched, ["debounceMs", "historyEnabled"]);
    assert!(
        !touched
            .iter()
            .any(|key| *key == "activeProvider" || *key == "targetHistory")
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
    let app = patches[0].app.as_ref().expect("app patch");
    assert_eq!(app.debounce_ms, Some(600));
    assert!(app.theme.is_none());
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
        .change_retention(HistoryRetentionMode::Last30Days);
    let patches = harness.port.update_patches.borrow();
    let first = patches[0].app.as_ref().expect("app patch");
    assert_eq!(first.history_enabled, Some(false));
    assert!(first.history_retention_mode.is_none());
    let second = patches[1].app.as_ref().expect("app patch");
    assert_eq!(
        second.history_retention_mode,
        Some(HistoryRetentionMode::Last30Days)
    );
    assert!(second.history_enabled.is_none());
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
