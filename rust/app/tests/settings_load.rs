mod settings_common;

use opentranslate_core::settings::SettingsWriteReason;
use opentranslate_core::types::settings::Theme;
use serde_json::json;
use settings_common::{DEFAULT_BYTES, Fixture, default_file, snapshot_json};

const UNREADABLE_APP_TEXT: &str = "Settings can't be saved: the settings file could not be read.";
const NEWER_APP_TEXT: &str =
    "Settings can't be saved: they were written by a newer version of OpenTranslate.";

#[test]
fn corrupt_file_is_quarantined_and_defaults_return() {
    let fixture = Fixture::new();
    fixture.seed_text("{ not valid json");
    let snapshot = fixture.get();
    assert_eq!(snapshot.app.debounce_ms, 350);
    assert!(fixture.quarantined());
    assert!(!fixture.exists());
}

#[test]
fn array_root_is_quarantined_and_defaults_return() {
    let fixture = Fixture::new();
    fixture.seed_text(r#"[1,2,"three"]"#);
    let snapshot = fixture.get();
    assert_eq!(snapshot.app.debounce_ms, 350);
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
fn quarantine_appends_suffixes_until_the_name_is_free() {
    let fixture = Fixture::new();
    fixture.seed_text("{ first");
    fixture.get();
    fixture.seed_text("{ second");
    fixture.get();
    fixture.seed_text("{ third");
    fixture.get();
    assert_eq!(fixture.quarantine_text(""), "{ first");
    assert_eq!(fixture.quarantine_text("-1"), "{ second");
    assert_eq!(fixture.quarantine_text("-2"), "{ third");
    assert!(fixture.quarantine_named("").is_file());
}

#[test]
fn wrong_values_load_their_defaults_without_quarantine() {
    let fixture = Fixture::new();
    let mut file = default_file();
    file["app"]["debounceMs"] = json!("x");
    file["app"]["theme"] = json!("neon");
    file["app"]["shortcuts"] = json!("none");
    file["providers"]["libretranslate"] = json!([]);
    fixture.seed(&file);
    let snapshot = fixture.get();
    assert_eq!(snapshot.app.debounce_ms, 350);
    assert_eq!(snapshot.app.theme, Theme::System);
    assert_eq!(
        snapshot.app.shortcuts.quick_translate,
        "CommandOrControl+C+C"
    );
    assert_eq!(
        snapshot_json(&snapshot)["providers"]["libretranslate"]["endpoint"],
        json!("https://libretranslate.com")
    );
    assert!(!fixture.quarantined());
    assert_eq!(fixture.block(), None);
}

#[test]
fn invalid_provider_fields_heal_field_by_field_without_quarantine() {
    let fixture = Fixture::new();
    let mut file = default_file();
    file["providers"]["libretranslate"]["endpoint"] = json!("ftp://x");
    file["providers"]["google"]["enabled"] = json!(true);
    fixture.seed(&file);
    let providers = snapshot_json(&fixture.get())["providers"].clone();
    assert_eq!(providers["libretranslate"]["endpoint"], json!("ftp://x"));
    assert_eq!(providers["libretranslate"]["enabled"], json!(false));
    assert_eq!(providers["google"]["enabled"], json!(true));
    assert!(!fixture.quarantined());
    assert!(fixture.read_text().contains("ftp://x"));
}

#[test]
fn saving_another_field_keeps_the_saved_endpoint_text_in_the_file() {
    let fixture = Fixture::new();
    let mut file = default_file();
    file["providers"]["libretranslate"]["enabled"] = json!(true);
    file["providers"]["libretranslate"]["endpoint"] = json!("ftp://own-server.example/v1");
    fixture.seed(&file);
    fixture
        .update(json!({"app": {"theme": "dark"}}))
        .expect("theme save");
    assert!(
        fixture
            .read_text()
            .contains("\"endpoint\": \"ftp://own-server.example/v1\"")
    );
    assert_eq!(
        fixture.get().providers["libretranslate"]["endpoint"],
        json!("ftp://own-server.example/v1")
    );
    assert_eq!(
        fixture.get().providers["libretranslate"]["enabled"],
        json!(true)
    );
}

#[test]
fn schema_version_newer_than_the_current_one_loads_read_only() {
    let fixture = Fixture::new();
    let mut file = default_file();
    file["schemaVersion"] = json!(2);
    file["app"]["theme"] = json!("dark");
    fixture.seed(&file);
    let seeded = fixture.read_text();
    let snapshot = fixture.get();
    assert!(!fixture.quarantined());
    assert_eq!(snapshot.app.theme, Theme::Dark);
    let block = fixture.block().expect("newer file blocks writes");
    assert_eq!(block.reason, SettingsWriteReason::NewerVersion);
    assert_eq!(block.path, fixture.file_path_text());
    assert_eq!(block.detail, "schemaVersion 2");
    let parts = settings_common::internal_parts(
        fixture
            .update(json!({"app": {"debounceMs": 400}}))
            .expect_err("blocked"),
    );
    assert_eq!(parts.app_text, NEWER_APP_TEXT);
    assert_eq!(parts.detail.as_deref(), Some("schemaVersion 2"));
    let error = fixture.reset().expect_err("blocked");
    assert_eq!(
        settings_common::internal_parts(error).app_text,
        NEWER_APP_TEXT
    );
    assert_eq!(fixture.read_text(), seeded);
    assert_eq!(fixture.get().app.theme, Theme::Dark);
}

#[test]
fn fractional_newer_schema_version_blocks_with_a_plain_detail() {
    let fixture = Fixture::new();
    let mut file = default_file();
    file["schemaVersion"] = json!(2.5);
    fixture.seed(&file);
    fixture.get();
    let block = fixture.block().expect("2.5 is newer");
    assert_eq!(block.detail, "schemaVersion 2.5");
    let whole = {
        let fixture = Fixture::new();
        let mut file = default_file();
        file["schemaVersion"] = json!(2.0);
        fixture.seed(&file);
        fixture.get();
        fixture.block().expect("block")
    };
    assert_eq!(whole.detail, "schemaVersion 2");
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

#[test]
fn unreadable_file_loads_defaults_blocks_writes_and_never_overwrites() {
    let fixture = Fixture::new();
    let mut file = default_file();
    file["app"]["debounceMs"] = json!(600);
    fixture.seed(&file);
    let seeded = fixture.read_text();
    fixture.set_file_mode(0o000);
    assert_eq!(fixture.get().app.debounce_ms, 350);
    let block = fixture.block().expect("write block");
    assert_eq!(block.reason, SettingsWriteReason::Unreadable);
    assert_eq!(block.path, fixture.file_path_text());
    assert_eq!(
        block.detail,
        format!("{}: PermissionDenied", fixture.file_path_text())
    );
    let value = serde_json::to_value(&block).expect("serializable");
    assert_eq!(value["reason"], json!("unreadable"));
    let error = fixture
        .update(json!({"app": {"debounceMs": 400}}))
        .expect_err("blocked");
    assert_eq!(error.category_id(), "internal_app_error");
    let parts = settings_common::internal_parts(error);
    assert_eq!(parts.name, "AppError");
    assert_eq!(parts.app_text, UNREADABLE_APP_TEXT);
    assert_eq!(
        parts.message,
        format!("{UNREADABLE_APP_TEXT} {}", block.detail)
    );
    let error = fixture.reset().expect_err("blocked");
    assert_eq!(
        settings_common::internal_parts(error).app_text,
        UNREADABLE_APP_TEXT
    );
    fixture.set_file_mode(0o600);
    assert_eq!(fixture.read_text(), seeded);
}

#[test]
fn update_retries_the_read_and_applies_to_reloaded_settings() {
    let fixture = Fixture::new();
    let mut file = default_file();
    file["app"]["debounceMs"] = json!(600);
    file["app"]["theme"] = json!("dark");
    fixture.seed(&file);
    fixture.set_file_mode(0o000);
    assert_eq!(fixture.get().app.theme, Theme::System);
    fixture.set_file_mode(0o600);
    let snapshot = snapshot_json(
        &fixture
            .update(json!({"app": {"debounceMs": 800}}))
            .expect("retry reloads and applies"),
    );
    assert_eq!(snapshot["app"]["theme"], json!("dark"));
    assert_eq!(snapshot["app"]["debounceMs"], json!(800));
    assert!(fixture.block().is_none());
    fixture.reset().expect("reset after recovery");
    assert_eq!(fixture.read_text(), DEFAULT_BYTES);
}

#[test]
fn read_retry_switches_the_block_when_the_file_grew_newer() {
    let fixture = Fixture::new();
    let mut file = default_file();
    file["schemaVersion"] = json!(2);
    fixture.seed(&file);
    let seeded = fixture.read_text();
    fixture.set_file_mode(0o000);
    fixture.get();
    let first = fixture.block().expect("unreadable first");
    assert_eq!(first.reason, SettingsWriteReason::Unreadable);
    fixture.set_file_mode(0o600);
    let parts = settings_common::internal_parts(
        fixture
            .update(json!({"app": {"debounceMs": 400}}))
            .expect_err("newer blocks"),
    );
    assert_eq!(parts.app_text, NEWER_APP_TEXT);
    assert_eq!(parts.detail.as_deref(), Some("schemaVersion 2"));
    let after = fixture.block().expect("newer after retry");
    assert_eq!(after.reason, SettingsWriteReason::NewerVersion);
    assert_eq!(fixture.read_text(), seeded);
}
