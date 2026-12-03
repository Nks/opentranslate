mod settings_common;

use serde_json::json;
use settings_common::{Fixture, default_file, snapshot_json};

#[test]
fn update_of_one_provider_slice_keeps_the_other_slice_at_its_stored_values() {
    let fixture = Fixture::new();
    fixture
        .update(json!({
            "providers": {
                "libretranslate": {"enabled": true, "endpoint": "http://localhost:5000"}
            }
        }))
        .expect("libre first");
    let snapshot = snapshot_json(
        &fixture
            .update(json!({"providers": {"google": {"enabled": true}}}))
            .expect("google second"),
    );
    assert_eq!(snapshot["providers"]["google"]["enabled"], json!(true));
    assert_eq!(
        snapshot["providers"]["libretranslate"]["enabled"],
        json!(true)
    );
    assert_eq!(
        snapshot["providers"]["libretranslate"]["endpoint"],
        json!("http://localhost:5000")
    );
    let after_restart = snapshot_json(&fixture.get());
    assert_eq!(
        after_restart["providers"]["libretranslate"]["endpoint"],
        json!("http://localhost:5000")
    );
    assert_eq!(after_restart["providers"]["google"]["enabled"], json!(true));
}

#[test]
fn null_clears_the_provider_id_and_the_target_language() {
    let fixture = Fixture::new();
    fixture
        .update(json!({
            "app": {
                "activeProvider": {
                    "providerId": "google",
                    "targetLanguage": "es",
                    "sourceSelection": {"mode": "explicit", "code": "en"}
                }
            }
        }))
        .expect("set");
    let cleared = fixture
        .update(json!({"app": {"activeProvider": {"providerId": null, "targetLanguage": null}}}))
        .expect("clear");
    assert!(cleared.app.active_provider.provider_id.is_none());
    assert!(cleared.app.active_provider.target_language.is_none());
    assert_eq!(
        cleared.app.active_provider.source_selection,
        opentranslate_core::types::translation::SourceLanguageSelection::Explicit {
            code: "en".to_owned()
        }
    );
    let after_restart = fixture.get();
    assert!(after_restart.app.active_provider.provider_id.is_none());
    assert!(after_restart.app.active_provider.target_language.is_none());
}

#[test]
fn update_applies_to_the_file_on_disk_even_without_an_earlier_get() {
    let fixture = Fixture::new();
    let mut file = default_file();
    file["app"]["theme"] = json!("dark");
    file["app"]["debounceMs"] = json!(600);
    fixture.seed(&file);
    let snapshot = snapshot_json(
        &fixture
            .update(json!({"app": {"debounceMs": 800}}))
            .expect("update"),
    );
    assert_eq!(snapshot["app"]["theme"], json!("dark"));
    assert_eq!(snapshot["app"]["debounceMs"], json!(800));
    assert!(fixture.read_text().contains("\"theme\": \"dark\""));
    assert!(fixture.read_text().contains("\"debounceMs\": 800"));
}

#[test]
fn a_file_changed_by_another_process_survives_the_next_update() {
    let fixture = Fixture::new();
    fixture
        .update(json!({"app": {"theme": "dark"}}))
        .expect("first");
    let mut file: serde_json::Value =
        serde_json::from_str(&fixture.read_text()).expect("written json");
    file["app"]["debounceMs"] = json!(700);
    fixture.seed(&file);
    let snapshot = snapshot_json(
        &fixture
            .update(json!({"app": {"theme": "light"}}))
            .expect("update"),
    );
    assert_eq!(snapshot["app"]["debounceMs"], json!(700));
    assert_eq!(snapshot["app"]["theme"], json!("light"));
}

#[test]
fn a_file_made_newer_after_the_last_get_blocks_update_and_reset() {
    let fixture = Fixture::new();
    fixture
        .update(json!({"app": {"theme": "dark"}}))
        .expect("first");
    let before = fixture.read_text();
    let mut newer: serde_json::Value = serde_json::from_str(&before).expect("written json");
    newer["schemaVersion"] = json!(2);
    fixture.seed(&newer);
    let error = fixture
        .update(json!({"app": {"theme": "light"}}))
        .expect_err("newer blocks");
    assert!(settings_common::read_only_message(error).starts_with(
        "Settings can't be saved: they were written by a newer version of OpenTranslate."
    ));
    fixture.reset().expect_err("newer blocks");
    assert_eq!(fixture.read_text(), newer.to_string());
}

#[test]
fn a_file_made_unreadable_after_the_last_get_blocks_update_and_reset() {
    let fixture = Fixture::new();
    fixture
        .update(json!({"app": {"theme": "dark"}}))
        .expect("first");
    fixture.set_file_mode(0o000);
    let error = fixture
        .update(json!({"app": {"theme": "light"}}))
        .expect_err("unreadable blocks");
    assert!(
        settings_common::read_only_message(error)
            .starts_with("Settings can't be saved: the settings file could not be read.")
    );
    let error = fixture.reset().expect_err("unreadable blocks");
    assert!(
        settings_common::read_only_message(error)
            .starts_with("Settings can't be saved: the settings file could not be read.")
    );
    fixture.set_file_mode(0o600);
    assert!(fixture.read_text().contains("\"theme\": \"dark\""));
}

#[test]
fn the_saved_file_is_owner_only() {
    let fixture = Fixture::new();
    fixture.seed_text(r#"{"app":{"theme":"dark"}}"#);
    fixture.set_file_mode(0o666);
    fixture
        .update(json!({"app": {"debounceMs": 600}}))
        .expect("update");
    assert_eq!(fixture.file_mode(), 0o600);
    fixture.reset().expect("reset");
    assert_eq!(fixture.file_mode(), 0o600);
}

#[test]
fn a_leftover_temporary_file_of_this_process_id_does_not_stop_a_save() {
    let fixture = Fixture::new();
    fixture
        .update(json!({"app": {"debounceMs": 600}}))
        .expect("first");
    let leftover_name = format!("settings.json.tmp-{}", std::process::id());
    std::fs::write(fixture.join(&leftover_name), "stale from a dead run").expect("leftover");
    fixture
        .update(json!({"app": {"debounceMs": 700}}))
        .expect("the name belongs to this process, saving continues");
    assert!(fixture.read_text().contains("\"debounceMs\": 700"));
    assert!(
        !fixture.entries().iter().any(|name| name.contains(".tmp-")),
        "the leftover temporary must be consumed"
    );
}

#[test]
fn a_failed_write_leaves_the_old_file_whole() {
    let fixture = Fixture::new();
    fixture
        .update(json!({"app": {"debounceMs": 600}}))
        .expect("first");
    let before = fixture.read_text();
    fixture.set_dir_mode(0o500);
    let error = fixture
        .update(json!({"app": {"debounceMs": 700}}))
        .expect_err("write blocked");
    assert_eq!(error.category_id(), "internal_app_error");
    assert_eq!(fixture.read_text(), before);
    assert_eq!(fixture.get().app.debounce_ms, 600);
    fixture.set_dir_mode(0o700);
    fixture
        .update(json!({"app": {"debounceMs": 700}}))
        .expect("writer not stalled");
}

#[test]
fn reset_reads_the_file_first_so_a_newer_file_blocks_it() {
    let fixture = Fixture::new();
    let mut file = default_file();
    file["schemaVersion"] = json!(2);
    fixture.seed(&file);
    fixture.get();
    let error = fixture.reset().expect_err("newer blocks");
    assert!(settings_common::read_only_message(error).starts_with(
        "Settings can't be saved: they were written by a newer version of OpenTranslate."
    ));
    assert_eq!(fixture.read_text(), file.to_string());
}
