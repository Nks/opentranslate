mod support;

use std::fs;
use std::sync::Arc;

use opentranslate_core::HistoryService;
use opentranslate_core::types::settings::SettingsPatch;
use serde_json::json;
use support::{
    FakeSettings, FixedClock, START_MS, SeqIds, TempDir, add_text, base_add, harness, ids_of,
    request,
};

const HEAD: &str = "History store is unavailable. better-sqlite3 failed to initialise: ";
const TAIL: &str = ". Reinstall (pnpm install) \u{2014} postinstall rebuilds the native module against the current Electron ABI.";

fn service_over_missing_dir(dir: &TempDir, settings: Arc<FakeSettings>) -> HistoryService {
    HistoryService::new(
        &dir.path().join("absent-subdir"),
        settings,
        Arc::new(FixedClock::new(START_MS)),
        Arc::new(SeqIds::default()),
    )
}

fn every_channel_fails(service: &HistoryService) -> Vec<opentranslate_core::CoreError> {
    let mut failures = Vec::new();
    failures.push(service.history_add(&request(base_add())).unwrap_err());
    failures.push(service.history_list(&request(json!({}))).unwrap_err());
    failures.push(
        service
            .history_search(&request(json!({"query": "x"})))
            .unwrap_err(),
    );
    failures.push(
        service
            .history_delete(&request(json!({"id": "x"})))
            .unwrap_err(),
    );
    failures.push(service.history_clear().unwrap_err());
    failures.push(
        service
            .history_toggle(&request(json!({"enabled": true})))
            .unwrap_err(),
    );
    failures
}

#[test]
fn add_returns_none_while_disabled_and_reads_settings_first() {
    let h = harness(false, "forever");
    assert!(
        h.service
            .history_add(&request(base_add()))
            .unwrap()
            .is_none()
    );
    assert_eq!(
        h.settings.loads.load(std::sync::atomic::Ordering::SeqCst),
        1
    );
    assert!(
        h.service
            .history_list(&request(json!({})))
            .unwrap()
            .is_empty()
    );
    assert!(h.settings.patches.lock().unwrap().is_empty());
}

#[test]
fn toggle_writes_the_flag_then_gates_add_and_untouched_channels() {
    let h = harness(true, "forever");
    add_text("kept", 0, &h);
    h.service
        .history_toggle(&request(json!({"enabled": false})))
        .unwrap();
    assert_eq!(
        h.settings.patches.lock().unwrap().clone(),
        vec![json!({ "historyEnabled": false })]
    );
    assert!(
        h.service
            .history_add(&request(base_add()))
            .unwrap()
            .is_none()
    );
    let rows = h.service.history_list(&request(json!({}))).unwrap();
    assert_eq!(ids_of(&rows).len(), 1);
    h.service
        .history_search(&request(json!({"query": "kept"})))
        .unwrap();
    h.service.history_clear().unwrap();
    assert!(
        h.service
            .history_list(&request(json!({})))
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        h.settings.patches.lock().unwrap().len(),
        1,
        "clear and list must not touch settings"
    );
}

#[test]
fn toggle_forwards_the_raw_value_and_propagates_settings_rejection() {
    let h = harness(true, "forever");
    h.service
        .history_toggle(&request(json!({"enabled": true})))
        .unwrap();
    h.service
        .history_toggle(&request(json!({"enabled": "yes"})))
        .unwrap_err();
    let absent = h.service.history_toggle(&request(json!({}))).unwrap_err();
    assert_eq!(absent.category_id(), "unknown");
    assert_eq!(absent.error_name(), "Error");
    assert_eq!(
        absent.rendered(),
        "[unknown] Error: Invalid settings update at app.historyEnabled: \
         must be true or false"
    );
    let patches = h.settings.patches.lock().unwrap().clone();
    assert_eq!(patches[1], json!({ "historyEnabled": "yes" }));
    assert_eq!(patches[2], json!({ "historyEnabled": null }));
    assert_eq!(
        patches.len(),
        3,
        "an absent enabled reaches the settings store as null and is refused there"
    );
}

#[test]
fn toggle_patch_matches_the_settings_patch_contract_shape() {
    let patch: SettingsPatch =
        serde_json::from_value(json!({ "app": { "historyEnabled": false } })).unwrap();
    assert_eq!(patch.app, Some(json!({ "historyEnabled": false })));
    assert_eq!(patch.providers, None);
}

#[test]
fn unavailable_init_failure_gates_every_channel() {
    let dir = TempDir::new();
    let settings = Arc::new(FakeSettings::new(true, "forever"));
    let service = service_over_missing_dir(&dir, settings.clone());
    let failures = every_channel_fails(&service);
    assert_eq!(failures.len(), 6);
    for error in &failures {
        assert_eq!(error.category_id(), "unknown");
        assert_eq!(error.error_name(), "Error");
        assert_eq!(error.parts().app_text, format!("{HEAD}{TAIL}"));
        assert!(error.parts().detail.is_some());
        assert!(error.parts().message.starts_with(HEAD));
        assert!(error.parts().message.ends_with(TAIL));
        assert_ne!(error.parts().message, error.parts().app_text);
    }
    assert!(settings.patches.lock().unwrap().is_empty());
    assert!(!dir.path().join("absent-subdir").exists());
}

#[test]
fn corrupt_database_file_fails_open_like_the_init_gate() {
    let dir = TempDir::new();
    fs::write(dir.path().join("history.db"), "this is not a database").unwrap();
    let settings = Arc::new(FakeSettings::new(true, "forever"));
    let service = HistoryService::new(
        dir.path(),
        settings,
        Arc::new(FixedClock::new(START_MS)),
        Arc::new(SeqIds::default()),
    );
    let error = service.history_list(&request(json!({}))).unwrap_err();
    assert_eq!(error.category_id(), "unknown");
    assert_eq!(error.error_name(), "Error");
    assert_eq!(error.parts().app_text, format!("{HEAD}{TAIL}"));
    assert!(error.parts().detail.is_some());
}
