use crate::settings::copy;
use crate::settings::ports::{FakePort, OutcomeQueue};
use crate::settings::test_support::{
    app_error, google_descriptor, harness, saved_snapshot, snapshot_with_active, write_block_error,
};
use opentranslate_core::types::providers::ProviderValue;
use opentranslate_core::types::settings::{AppSettingsPatch, SettingsPatch, Theme};

fn app_keys(patch: &AppSettingsPatch) -> Vec<&'static str> {
    let mut keys: Vec<&'static str> = Vec::new();
    if patch.theme.is_some() {
        keys.push("theme");
    }
    if patch.debounce_ms.is_some() {
        keys.push("debounceMs");
    }
    if patch.history_enabled.is_some() {
        keys.push("historyEnabled");
    }
    if patch.history_retention_mode.is_some() {
        keys.push("historyRetentionMode");
    }
    if patch.shortcuts.is_some() {
        keys.push("shortcuts");
    }
    if patch.advanced.is_some() {
        keys.push("advanced");
    }
    if patch.active_provider.is_some() {
        keys.push("activeProvider");
    }
    if patch.target_history.is_some() {
        keys.push("targetHistory");
    }
    keys
}

fn taken_keys(patches: &[SettingsPatch]) -> Vec<&'static str> {
    patches
        .iter()
        .filter_map(|patch| patch.app.as_ref())
        .flat_map(app_keys)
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
    assert!(carried.contains(&"theme"));
    assert!(carried.contains(&"debounceMs"));
    harness.session.change_history_enabled(false);
    let third = {
        let patches = harness.port.update_patches.borrow();
        app_keys(patches[2].app.as_ref().expect("app patch"))
    };
    assert_eq!(third, ["historyEnabled"]);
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
        .change_provider_field("google", "projectId", &ProviderValue::text("proj"));
    harness.session.change_theme(Theme::Dark);
    let patches = harness.port.update_patches.borrow();
    let carried = patches[1].providers.get("google").expect("google slice");
    assert_eq!(carried.values["projectId"], ProviderValue::text("proj"));
    let carried_app = patches[1].app.as_ref().expect("no app part");
    assert_eq!(app_keys(carried_app), ["theme"]);
}

#[test]
fn a_refused_app_key_rides_the_next_provider_save() {
    let port = FakePort {
        update_outcomes: OutcomeQueue::new(vec![Err(write_block_error()), Ok(saved_snapshot())]),
        ..FakePort::default()
    };
    let harness = harness(port);
    harness.session.change_theme(Theme::Light);
    harness.session.change_provider_field(
        "libretranslate",
        "endpoint",
        &ProviderValue::text("https://x"),
    );
    let patches = harness.port.update_patches.borrow();
    let fields = patches[1].providers.get("libretranslate").expect("slice");
    assert_eq!(fields.values["endpoint"], ProviderValue::text("https://x"));
    assert_eq!(
        app_keys(patches[1].app.as_ref().expect("app patch")),
        ["theme"]
    );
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
        ["historyEnabled"]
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
    assert_eq!(taken_keys(&patches), ["theme", "debounceMs"]);
}

#[test]
fn shortcut_edits_patch_only_the_shortcuts_key() {
    let mut first_saved = saved_snapshot();
    first_saved.app.shortcuts.quick_translate = "Ctrl+K+K".to_owned();
    let mut second_saved = first_saved.clone();
    second_saved.app.shortcuts.quick_translate_enabled = false;
    let port = FakePort {
        get_outcome: OutcomeQueue::new(vec![Ok(snapshot_with_active(Some("google")))]),
        update_outcomes: OutcomeQueue::new(vec![Ok(first_saved), Ok(second_saved)]),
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
        ["shortcuts"]
    );
    let shortcuts = patches[0]
        .app
        .as_ref()
        .and_then(|app| app.shortcuts.as_ref())
        .expect("shortcuts patch");
    assert_eq!(shortcuts.quick_translate.as_deref(), Some("Ctrl+K+K"));
    assert_eq!(
        shortcuts.open_main.as_deref(),
        Some("CommandOrControl+Shift+T")
    );
    assert_eq!(shortcuts.quick_translate_enabled, Some(true));
    let second = patches[1]
        .app
        .as_ref()
        .and_then(|app| app.shortcuts.as_ref())
        .expect("shortcuts patch");
    assert_eq!(second.quick_translate_enabled, Some(false));
    assert_eq!(second.quick_translate.as_deref(), Some("Ctrl+K+K"));
    let events = harness.host.take();
    assert!(!events.contains(&"settings-saved:reset".to_owned()));
    assert_eq!(
        events
            .iter()
            .filter(|event| *event == "settings-saved:app")
            .count(),
        2
    );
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
        ["advanced"]
    );
    let advanced = patches[0]
        .app
        .as_ref()
        .and_then(|app| app.advanced.as_ref())
        .expect("advanced patch");
    assert_eq!(advanced.request_timeout_ms, Some(20_000));
}
