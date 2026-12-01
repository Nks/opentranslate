mod settings_common;

use serde_json::json;
use settings_common::{Fixture, default_file, snapshot_json};

#[test]
fn corrupt_file_is_quarantined_and_defaults_return() {
    let fixture = Fixture::new();
    fixture.seed_text("{ not valid json");
    let snapshot = fixture.get();
    assert_eq!(snapshot.app.debounce_ms.value(), 350.0);
    assert!(fixture.quarantined());
    assert!(!fixture.exists());
}

#[test]
fn quarantine_file_keeps_the_original_name_as_prefix() {
    let fixture = Fixture::new();
    fixture.seed_text("{x");
    fixture.get();
    let quarantined = fixture
        .entries()
        .into_iter()
        .find(|name| name.starts_with("settings.json.corrupted-"))
        .expect("quarantine entry");
    assert_eq!(
        quarantined,
        "settings.json.corrupted-2023-11-14T22-13-20-000Z"
    );
}

#[test]
fn invalid_app_in_file_is_quarantined() {
    let fixture = Fixture::new();
    let mut file = default_file();
    file["app"]["debounceMs"] = json!("x");
    fixture.seed(&file);
    let snapshot = fixture.get();
    assert!(snapshot.app.history_enabled);
    assert!(fixture.quarantined());
}

#[test]
fn legacy_scalar_active_provider_is_migrated_without_quarantine() {
    let fixture = Fixture::new();
    let mut file = default_file();
    file["app"]["activeProvider"] = json!("google");
    fixture.seed(&file);
    let snapshot = fixture.get();
    assert_eq!(
        snapshot.app.active_provider.provider_id.as_deref(),
        Some("google")
    );
    assert!(fixture.exists());
    assert!(!fixture.quarantined());
}

#[test]
fn missing_backfill_keys_load_with_defaults() {
    let fixture = Fixture::new();
    let mut file = default_file();
    let app = file["app"].as_object_mut().expect("app");
    app.remove("showTray");
    app.remove("closeBehavior");
    app.remove("targetHistory");
    fixture.seed(&file);
    let snapshot = fixture.get();
    assert!(snapshot.app.show_tray);
    assert!(!fixture.quarantined());
    assert_eq!(snapshot.app.target_history, Vec::<String>::new());
    assert_eq!(
        snapshot_json(&snapshot)["app"]["closeBehavior"],
        json!("ask")
    );
}

#[test]
fn schema_version_zero_quarantines() {
    let fixture = Fixture::new();
    let mut file = default_file();
    file["schemaVersion"] = json!(0);
    fixture.seed(&file);
    fixture.get();
    assert!(fixture.quarantined());
}

#[test]
fn missing_schema_version_loads() {
    let fixture = Fixture::new();
    let mut file = default_file();
    file.as_object_mut().expect("map").remove("schemaVersion");
    fixture.seed(&file);
    let snapshot = fixture.get();
    assert_eq!(snapshot.app.debounce_ms.value(), 350.0);
    assert!(!fixture.quarantined());
}

#[test]
fn missing_providers_key_quarantines() {
    let fixture = Fixture::new();
    let mut file = default_file();
    file.as_object_mut().expect("map").remove("providers");
    fixture.seed(&file);
    fixture.get();
    assert!(fixture.quarantined());
}

#[test]
fn invalid_provider_slice_heals_to_defaults_without_quarantine() {
    let fixture = Fixture::new();
    let mut file = default_file();
    file["providers"]["libretranslate"]["endpoint"] = json!("ftp://x");
    file["providers"]["google"]["enabled"] = json!(true);
    fixture.seed(&file);
    let providers = snapshot_json(&fixture.get())["providers"].clone();
    assert_eq!(
        providers["libretranslate"]["endpoint"],
        json!("https://libretranslate.com")
    );
    assert_eq!(providers["google"]["enabled"], json!(true));
    assert!(!fixture.quarantined());
    assert!(fixture.read_text().contains("ftp://x"));
}

#[test]
fn extra_provider_ids_are_dropped_from_the_response() {
    let fixture = Fixture::new();
    let mut file = default_file();
    file["providers"]["bogus"] = json!({"a": 1});
    fixture.seed(&file);
    let providers = snapshot_json(&fixture.get())["providers"].clone();
    let keys: Vec<&str> = providers
        .as_object()
        .expect("map")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(keys, ["google", "libretranslate"]);
    assert!(!fixture.quarantined());
}

#[test]
fn load_never_writes_and_sees_old_or_new_atomically() {
    let fixture = Fixture::new();
    fixture.get();
    assert!(!fixture.exists());
    fixture
        .update(json!({"app": {"debounceMs": 800}}))
        .expect("update");
    let first = fixture.read_text();
    fixture.get();
    assert_eq!(fixture.read_text(), first);
}
