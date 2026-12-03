use crate::settings::ports::{FakePort, OutcomeQueue};
use crate::settings::test_support::{
    harness, saved_snapshot, snapshot_with_active, write_block_error,
};
use opentranslate_core::types::providers::ProviderValue;
use opentranslate_core::types::settings::{
    GoogleAuthMode, GoogleSettings, LibreSettings, SettingsSnapshot, Theme,
};

fn saved_slice_snapshot(provider_id: &str, enabled: bool) -> SettingsSnapshot {
    let mut snapshot = snapshot_with_active(Some(provider_id));
    if provider_id == "google" {
        snapshot.providers.google = GoogleSettings {
            enabled,
            auth_mode: GoogleAuthMode::ApiKey,
            ..GoogleSettings::default()
        };
    } else {
        snapshot.providers.libretranslate = LibreSettings {
            enabled,
            endpoint: "https://x".to_owned(),
            ..LibreSettings::default()
        };
    }
    snapshot
}

fn settings_saved_count(events: &[String], kind: &str) -> usize {
    events
        .iter()
        .filter(|event| *event == &format!("settings-saved:{kind}"))
        .count()
}

#[test]
fn a_provider_field_change_reports_its_provider_change_and_never_probes_from_the_session() {
    let port = FakePort {
        get_outcome: OutcomeQueue::new(vec![Ok(saved_slice_snapshot("google", true))]),
        update_outcomes: OutcomeQueue::new(vec![Ok(saved_slice_snapshot("google", true))]),
        ..FakePort::default()
    };
    let harness = harness(port);
    harness.session.load();
    let _ignored = harness.host.take();
    harness
        .session
        .change_provider_field("google", "projectId", &ProviderValue::text("proj"));
    let patches = harness.port.update_patches.borrow();
    let google = patches[0].providers.get("google").expect("google slice");
    assert_eq!(google.values.len(), 1);
    assert_eq!(google.values["projectId"], ProviderValue::text("proj"));
    assert!(harness.port.check_requests.borrow().is_empty());
    let events = harness.host.take();
    assert_eq!(settings_saved_count(&events, "provider:google"), 1);
    assert!(!events.iter().any(|event| event.starts_with("failure:")));
    let state = harness.state.borrow();
    assert_eq!(
        state.slice("google")["projectId"],
        ProviderValue::text("proj")
    );
}

#[test]
fn endpoint_and_enable_edits_each_report_their_provider_change() {
    let port = FakePort {
        update_outcomes: OutcomeQueue::new(vec![
            Ok(saved_slice_snapshot("libretranslate", false)),
            Ok(saved_slice_snapshot("libretranslate", true)),
        ]),
        ..FakePort::default()
    };
    let harness = harness(port);
    harness.session.change_provider_field(
        "libretranslate",
        "endpoint",
        &ProviderValue::text("https://x"),
    );
    let events = harness.host.take();
    assert_eq!(settings_saved_count(&events, "provider:libretranslate"), 1);
    harness
        .session
        .change_provider_field("libretranslate", "enabled", &ProviderValue::from(true));
    let events = harness.host.take();
    assert_eq!(settings_saved_count(&events, "provider:libretranslate"), 1);
    assert_eq!(settings_saved_count(&events, "app"), 0);
}

#[test]
fn a_first_run_endpoint_edit_reaches_the_main_window_without_the_session_knowing_an_active_id() {
    let first_saved = {
        let mut snapshot = saved_slice_snapshot("libretranslate", true);
        snapshot.providers.libretranslate.endpoint = "https://a".to_owned();
        snapshot
    };
    let second_saved = {
        let mut snapshot = saved_slice_snapshot("libretranslate", true);
        snapshot.providers.libretranslate.endpoint = "https://b".to_owned();
        snapshot
    };
    let port = FakePort {
        update_outcomes: OutcomeQueue::new(vec![Ok(first_saved), Ok(second_saved)]),
        ..FakePort::default()
    };
    let harness = harness(port);
    assert!(!harness.state.borrow().loaded);
    harness
        .session
        .change_provider_field("libretranslate", "enabled", &ProviderValue::from(true));
    let _events = harness.host.take();
    harness.session.change_provider_field(
        "libretranslate",
        "endpoint",
        &ProviderValue::text("https://b"),
    );
    let events = harness.host.take();
    assert_eq!(settings_saved_count(&events, "provider:libretranslate"), 1);
    assert!(harness.port.check_requests.borrow().is_empty());
    let applied = harness.host.applied_snapshots.borrow();
    assert_eq!(applied.len(), 2);
    assert_eq!(applied[1].providers.libretranslate.endpoint, "https://b");
    drop(applied);
    let state = harness.state.borrow();
    assert_eq!(
        state.slice("libretranslate")["endpoint"],
        ProviderValue::text("https://b")
    );
}

#[test]
fn a_save_carrying_refused_app_keys_and_provider_slices_reports_each_change_once() {
    let port = FakePort {
        update_outcomes: OutcomeQueue::new(vec![
            Err(write_block_error()),
            Err(write_block_error()),
            Ok(saved_snapshot()),
        ]),
        ..FakePort::default()
    };
    let harness = harness(port);
    harness.session.change_theme(Theme::Dark);
    harness
        .session
        .change_provider_field("google", "projectId", &ProviderValue::text("proj"));
    harness.session.change_provider_field(
        "libretranslate",
        "endpoint",
        &ProviderValue::text("https://y"),
    );
    let events = harness.host.take();
    let patches = harness.port.update_patches.borrow();
    assert!(patches[2].providers.contains_key("google"));
    assert!(patches[2].providers.contains_key("libretranslate"));
    drop(patches);
    assert_eq!(settings_saved_count(&events, "app"), 1);
    assert_eq!(settings_saved_count(&events, "provider:google"), 1);
    assert_eq!(settings_saved_count(&events, "provider:libretranslate"), 1);
}

#[test]
fn test_connection_only_probes_and_reports_no_saved_change() {
    let port = FakePort {
        check_outcomes: OutcomeQueue::new(vec![Ok(crate::settings::test_support::check_response(
            4, None,
        ))]),
        ..FakePort::default()
    };
    let harness = harness(port);
    harness.session.test_connection("libretranslate");
    assert_eq!(
        harness.port.check_requests.borrow().as_slice(),
        ["libretranslate".to_owned()]
    );
    assert!(harness.port.update_patches.borrow().is_empty());
    let events = harness.host.take();
    assert!(
        !events
            .iter()
            .any(|event| event.starts_with("settings-saved"))
    );
    assert!(!events.iter().any(|event| event.starts_with("secret-saved")));
}
