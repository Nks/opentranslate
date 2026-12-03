mod settings_common;

use opentranslate_core::settings::{SettingsPlatform, SettingsWriteReason, block_texts};
use opentranslate_core::types::settings::Theme;
use serde_json::json;
use settings_common::{Fixture, default_file, snapshot_json};

const UNREADABLE_APP_TEXT: &str = "Settings can't be saved: the settings file could not be read.";
const NEWER_APP_TEXT: &str =
    "Settings can't be saved: they were written by a newer version of OpenTranslate.";

#[test]
fn a_fraction_above_the_current_schema_version_blocks_writes() {
    let fixture = Fixture::new();
    let mut file = default_file();
    file["schemaVersion"] = json!(1.5);
    file["app"]["theme"] = json!("dark");
    fixture.seed(&file);
    let snapshot = fixture.get();
    assert_eq!(snapshot.app.theme, Theme::Dark);
    let block = fixture.block().expect("1.5 is newer than 1");
    assert_eq!(block.reason, SettingsWriteReason::NewerVersion);
    assert_eq!(block.detail, "schemaVersion 1.5");
    let parts = settings_common::internal_parts(
        fixture
            .update(json!({"app": {"debounceMs": 400}}))
            .expect_err("blocked"),
    );
    assert_eq!(parts.app_text, NEWER_APP_TEXT);
    assert!(fixture.read_text().contains("\"schemaVersion\":1.5"));
}

#[test]
fn a_schema_version_as_text_loads_the_current_one_without_a_block() {
    let fixture = Fixture::new();
    let mut file = default_file();
    file["schemaVersion"] = json!("2");
    fixture.seed(&file);
    let snapshot = snapshot_json(
        &fixture
            .update(json!({"app": {"debounceMs": 400}}))
            .expect("textual schema version does not block"),
    );
    assert_eq!(snapshot["app"]["debounceMs"], json!(400));
    assert!(fixture.block().is_none());
    assert!(fixture.read_text().contains("\"schemaVersion\": 1"));
}

#[test]
fn the_newer_file_reason_reaches_the_write_block_the_apps_read() {
    let fixture = Fixture::new();
    let mut file = default_file();
    file["schemaVersion"] = json!(2);
    fixture.seed(&file);
    fixture.get();
    let block = fixture.block().expect("apps read the block after loading");
    assert_eq!(block.reason, SettingsWriteReason::NewerVersion);
    assert_eq!(block.path, fixture.file_path_text());
    let (app_text, message) = block_texts(&block);
    assert_eq!(app_text, NEWER_APP_TEXT);
    assert_eq!(message, format!("{NEWER_APP_TEXT} schemaVersion 2"));
    let value = serde_json::to_value(&block).expect("serializable");
    assert_eq!(value["reason"], json!("newer-version"));
    let snapshot = fixture.get();
    assert_eq!(snapshot.app.debounce_ms, 350);
}

#[test]
fn bytes_that_are_not_utf8_are_damaged_and_quarantined_not_replaced() {
    let fixture = Fixture::new();
    let damaged: [u8; 10] = [b'{', b'"', b'a', b'"', b':', 0xFF, 0xFE, 0x00, 0x41, b'}'];
    std::fs::write(fixture.file_path(), damaged).expect("seed bytes");
    let snapshot = fixture.get();
    assert_eq!(snapshot.app.debounce_ms, 350);
    assert!(fixture.quarantined());
    assert_eq!(
        std::fs::read(fixture.quarantine_named("")).expect("quarantine bytes"),
        damaged
    );
    assert!(!fixture.exists());
    assert_eq!(fixture.block(), None);
}

#[test]
fn a_damaged_file_that_cannot_be_set_aside_blocks_writes() {
    let fixture = Fixture::new();
    fixture.seed_text("{ not json");
    let damaged = fixture.read_text();
    fixture.set_dir_mode(0o500);
    let snapshot = fixture.get();
    assert_eq!(snapshot.app.debounce_ms, 350);
    let block = fixture.block().expect("cannot quarantine means blocked");
    assert_eq!(block.reason, SettingsWriteReason::Unreadable);
    assert_eq!(
        block.detail,
        format!("{}: PermissionDenied", fixture.file_path_text())
    );
    let error = fixture
        .update(json!({"app": {"debounceMs": 400}}))
        .expect_err("blocked");
    let parts = settings_common::internal_parts(error);
    assert_eq!(parts.app_text, UNREADABLE_APP_TEXT);
    fixture.reset().expect_err("still blocked");
    assert_eq!(fixture.read_text(), damaged);
    fixture.set_dir_mode(0o700);
    fixture.get();
    assert!(fixture.quarantined());
    assert!(fixture.block().is_none());
    fixture
        .update(json!({"app": {"debounceMs": 400}}))
        .expect("writable again");
}

#[test]
fn darwin_load_falls_back_for_an_accelerator_macos_rejects() {
    let fixture = Fixture::with_platform(SettingsPlatform::Darwin);
    let mut file = default_file();
    file["app"]["shortcuts"]["quickTranslate"] = json!("C+C");
    file["app"]["shortcuts"]["openMain"] = json!("Ctrl+T");
    fixture.seed(&file);
    let snapshot = fixture.get();
    assert_eq!(
        snapshot.app.shortcuts.quick_translate,
        "CommandOrControl+C+C"
    );
    assert_eq!(snapshot.app.shortcuts.open_main, "Ctrl+T");
    let mut file = default_file();
    file["app"]["shortcuts"]["quickTranslate"] = json!("Ctrl+Shift+X");
    fixture.seed(&file);
    let snapshot = fixture.get();
    assert_eq!(
        snapshot.app.shortcuts.quick_translate, "Ctrl+Shift+X",
        "a valid mac accelerator must survive loading"
    );
}

#[test]
fn providers_section_of_the_wrong_type_is_damaged_and_set_aside() {
    let fixture = Fixture::new();
    let mut file = default_file();
    file["providers"] = json!("google");
    fixture.seed(&file);
    let damaged = fixture.read_text();
    let snapshot = fixture.get();
    assert_eq!(snapshot.app.debounce_ms, 350);
    let providers = snapshot_json(&fixture.get())["providers"].clone();
    assert_eq!(providers["google"]["authMode"], json!("service-account"));
    assert!(fixture.quarantined());
    assert_eq!(
        std::fs::read_to_string(fixture.quarantine_named("")).expect("copy"),
        damaged
    );
    assert_eq!(fixture.block(), None);
}

#[test]
fn app_section_of_the_wrong_type_is_damaged_and_set_aside() {
    let fixture = Fixture::new();
    let mut file = default_file();
    file["app"] = json!(7);
    fixture.seed(&file);
    let damaged = fixture.read_text();
    fixture.get();
    assert!(fixture.quarantined());
    assert_eq!(
        std::fs::read_to_string(fixture.quarantine_named("")).expect("copy"),
        damaged
    );
    assert!(!fixture.exists());
}

#[test]
fn a_file_nested_deeper_than_the_parser_limit_is_damaged_and_set_aside() {
    let fixture = Fixture::new();
    let nest = "[".repeat(200) + &"]".repeat(200);
    let deep = format!("{{\"app\":{nest}}}");
    fixture.seed_text(&deep);
    let snapshot = fixture.get();
    assert_eq!(snapshot.app.debounce_ms, 350);
    assert!(fixture.quarantined());
    assert_eq!(
        std::fs::read_to_string(fixture.quarantine_named("")).expect("copy"),
        deep
    );
    assert!(!fixture.exists());
    assert_eq!(fixture.block(), None);
}
