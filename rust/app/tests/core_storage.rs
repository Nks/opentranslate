mod core_support;

use std::fs;

use core_support::{
    HOUR_MS, START_ISO, START_MS, TempDir, add_default, core_harness, default_file_value,
    listed_ids, lookup_secret, pick, quarantine_stamp, remove, request, search_count,
    snapshot_json, store_secret, toggle,
};
use opentranslate_core::core::Core;
use opentranslate_core::deps::{DataDir, PathDataDir};
use opentranslate_core::history::iso_utc;
use opentranslate_core::settings::SettingsWriteReason;
use opentranslate_core::types::settings::{
    AppSettingsPatch, CloseBehavior, CredentialProfile, SettingsPatch, ShortcutsPatch,
};
use serde_json::{Value, json};

fn debounce_patch(ms: u32) -> SettingsPatch {
    SettingsPatch {
        app: Some(AppSettingsPatch {
            debounce_ms: Some(ms),
            ..AppSettingsPatch::default()
        }),
        ..SettingsPatch::default()
    }
}

fn history_enabled_patch(enabled: bool) -> SettingsPatch {
    SettingsPatch {
        app: Some(AppSettingsPatch {
            history_enabled: Some(enabled),
            ..AppSettingsPatch::default()
        }),
        ..SettingsPatch::default()
    }
}

#[test]
fn settings_channels_round_trip_through_core() {
    let harness = core_harness();
    assert!(harness.core.settings_write_block().is_none());
    let defaults = harness.core.settings_get().unwrap();
    assert_eq!(snapshot_json(&defaults)["app"]["debounceMs"], json!(350));
    let updated = harness.core.settings_update(&debounce_patch(600)).unwrap();
    assert_eq!(snapshot_json(&updated)["app"]["debounceMs"], json!(600));
    let written: Value = serde_json::from_str(&harness.dir.settings_text()).unwrap();
    assert_eq!(written["app"]["debounceMs"], json!(600));
    let reset = harness.core.settings_reset().unwrap();
    assert_eq!(snapshot_json(&reset)["app"]["debounceMs"], json!(350));
    let rewritten: Value = serde_json::from_str(&harness.dir.settings_text()).unwrap();
    assert_eq!(rewritten["app"]["debounceMs"], json!(350));
}

#[test]
fn settings_write_block_reports_a_newer_version_file() {
    let harness = core_harness();
    let mut file = default_file_value();
    file["schemaVersion"] = json!(2);
    harness.dir.write_settings(&file);
    assert!(harness.core.settings_get().is_ok());
    let block = harness.core.settings_write_block().expect("newer blocks");
    assert_eq!(block.reason, SettingsWriteReason::NewerVersion);
    let error = harness
        .core
        .settings_update(&debounce_patch(600))
        .expect_err("newer blocks writes");
    assert_eq!(error.category_id(), "internal_app_error");
    assert!(harness.core.settings_reset().is_err());
    assert_eq!(harness.events.events().len(), 0);
}

#[test]
fn pick_credentials_file_answers_in_band_through_core() {
    let harness = core_harness();
    let profile = Some(CredentialProfile::GoogleServiceAccount);
    let cancel = pick(&harness.core, None, profile);
    assert_eq!(cancel.file_path, None);
    assert!(cancel.validation.is_none());

    let good = harness.dir.path().join("good.json");
    let good_body = r#"{"client_email":"a@b.example","private_key":"key","project_id":"proj"}"#;
    fs::write(&good, good_body).unwrap();
    let picked = pick(
        &harness.core,
        Some(good.to_string_lossy().into_owned()),
        profile,
    );
    let verdict = picked.validation.expect("validated");
    assert!(verdict.ok);
    assert!(verdict.error.is_none());

    let bad = harness.dir.path().join("bad.json");
    fs::write(&bad, "{ not json").unwrap();
    let rejected = pick(
        &harness.core,
        Some(bad.to_string_lossy().into_owned()),
        profile,
    );
    let verdict = rejected.validation.expect("validated");
    assert!(!verdict.ok);
    assert_eq!(verdict.error.as_deref(), Some("File is not valid JSON."));

    let unvalidated = pick(&harness.core, Some("/definitely/missing".to_owned()), None);
    assert_eq!(
        unvalidated.file_path.as_deref(),
        Some("/definitely/missing")
    );
    assert!(unvalidated.validation.is_none());
}

#[test]
fn secrets_set_and_test_round_trip_through_core() {
    let harness = core_harness();
    let stored = store_secret(&harness.core, "libretranslate", "stored-value");
    assert!(stored.stored);
    assert!(!stored.ephemeral);
    let present = lookup_secret(&harness.core, "libretranslate");
    assert!(present.present);
    assert_eq!(present.last_updated.as_deref(), Some(START_ISO));
    let wiped = store_secret(&harness.core, "libretranslate", "   ");
    assert!(!wiped.stored);
    let cleared = lookup_secret(&harness.core, "libretranslate");
    assert!(!cleared.present);
    assert_eq!(cleared.last_updated, None);
    let unknown = harness
        .core
        .secrets_set(&request(json!({ "providerId": "deepl", "secret": "x" })))
        .expect_err("registry rejects unknown ids");
    assert_eq!(unknown.category_id(), "internal_app_error");
    assert_eq!(unknown.message(), "Unknown provider: deepl");
}

#[test]
fn history_channels_round_trip_through_core() {
    let harness = core_harness();
    let added = add_default(&harness.core).expect("enabled by default");
    assert_eq!(added.id, "00000001-0000-4000-8000-000000000000");
    assert_eq!(added.created_at, START_ISO);
    assert_eq!(
        listed_ids(&harness.core),
        vec!["00000001-0000-4000-8000-000000000000"]
    );
    assert_eq!(search_count(&harness.core, "Hello"), 1);
    assert_eq!(search_count(&harness.core, "goodbye"), 0);
    remove(&harness.core, &added.id);
    assert_eq!(listed_ids(&harness.core).len(), 0);
    remove(&harness.core, "00000000-0000-4000-8000-000000000000");
    add_default(&harness.core).expect("still enabled");
    harness.clock.set(START_MS + HOUR_MS);
    add_default(&harness.core).expect("still enabled");
    assert_eq!(
        listed_ids(&harness.core),
        vec![
            "00000003-0000-4000-8000-000000000000",
            "00000002-0000-4000-8000-000000000000"
        ]
    );
    harness.core.history_clear().unwrap();
    assert_eq!(listed_ids(&harness.core).len(), 0);

    toggle(&harness.core, false).unwrap();
    assert!(add_default(&harness.core).is_none());
    toggle(&harness.core, true).unwrap();
    assert!(add_default(&harness.core).is_some());
}

#[test]
fn one_clock_stamps_settings_history_and_secrets() {
    let harness = core_harness();
    let stamp_ms = START_MS + HOUR_MS;
    harness.clock.set(stamp_ms);
    harness.dir.write_settings_text("{ not json");
    assert!(harness.core.settings_get().is_ok());
    let quarantined = format!("settings.json.corrupted-{}", quarantine_stamp(stamp_ms));
    assert!(harness.dir.has_file(&quarantined));

    let history_ms = START_MS + 2 * HOUR_MS;
    harness.clock.set(history_ms);
    let entry = add_default(&harness.core).expect("defaults keep history enabled");
    assert_eq!(entry.created_at, iso_utc(history_ms));

    let secret_ms = START_MS + 4 * HOUR_MS;
    harness.clock.set(secret_ms);
    store_secret(&harness.core, "libretranslate", "stored-value");
    let lookup = lookup_secret(&harness.core, "libretranslate");
    assert_eq!(
        lookup.last_updated.as_deref(),
        Some(iso_utc(secret_ms).as_str())
    );
}

#[test]
fn history_honors_settings_changes_made_through_core() {
    let harness = core_harness();
    assert!(add_default(&harness.core).is_some());
    harness
        .core
        .settings_update(&history_enabled_patch(false))
        .unwrap();
    assert!(add_default(&harness.core).is_none());
    assert_eq!(listed_ids(&harness.core).len(), 1);
    toggle(&harness.core, true).unwrap();
    assert!(add_default(&harness.core).is_some());
    assert_eq!(listed_ids(&harness.core).len(), 2);
}

#[test]
fn reapply_events_follow_contract_note_one() {
    let harness = core_harness();
    let invalid = harness
        .core
        .settings_update(&debounce_patch(5_001))
        .expect_err("invalid value rejected");
    assert_eq!(invalid.category_id(), "internal_app_error");
    assert_eq!(harness.events.events().len(), 0);

    harness
        .core
        .settings_update(&SettingsPatch {
            app: Some(AppSettingsPatch {
                show_tray: Some(false),
                close_behavior: Some(CloseBehavior::Quit),
                shortcuts: Some(ShortcutsPatch {
                    quick_translate: Some("CommandOrControl+C+C".to_owned()),
                    open_main: Some("CommandOrControl+Shift+T".to_owned()),
                    quick_translate_enabled: Some(false),
                }),
                ..AppSettingsPatch::default()
            }),
            ..SettingsPatch::default()
        })
        .unwrap();
    assert_eq!(
        harness.events.events(),
        vec![
            "shortcuts:CommandOrControl+C+C|false",
            "tray:false",
            "close:quit"
        ]
    );

    toggle(&harness.core, false).unwrap();
    assert_eq!(harness.events.events().len(), 3);

    harness.core.settings_reset().unwrap();
    assert_eq!(
        harness.events.events(),
        vec![
            "shortcuts:CommandOrControl+C+C|false",
            "tray:false",
            "close:quit",
            "shortcuts:CommandOrControl+C+C|true",
            "tray:true",
            "close:ask",
        ]
    );

    let blocked = core_harness();
    let mut file = default_file_value();
    file["schemaVersion"] = json!(2);
    blocked.dir.write_settings(&file);
    blocked.core.settings_get().unwrap();
    let blocked_update = blocked.core.settings_update(&debounce_patch(600)).is_err();
    assert!(blocked_update);
    assert!(blocked.core.settings_reset().is_err());
    assert_eq!(blocked.events.events().len(), 0);
}

#[test]
fn core_is_send_and_sync_for_the_ui_threads() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<Core>();
}

#[test]
fn data_dir_root_is_the_folder_the_core_writes_into() {
    let dir = TempDir::new();
    let data_dir = PathDataDir::new(dir.path());
    assert_eq!(data_dir.root(), dir.path().to_path_buf());
    assert_eq!(
        data_dir.resolve("settings.json"),
        dir.path().join("settings.json")
    );
    let harness = core_harness();
    add_default(&harness.core).expect("enabled by default");
    assert!(harness.dir.has_file("history.db"));
}
