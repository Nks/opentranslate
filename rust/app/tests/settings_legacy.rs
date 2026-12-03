mod settings_common;

use opentranslate_core::types::settings::{CloseBehavior, HistoryRetentionMode, Theme};
use serde_json::json;
use settings_common::{Fixture, default_file, snapshot_json};

#[test]
fn real_old_file_with_string_active_provider_loads_the_selection_struct() {
    let fixture = Fixture::new();
    fixture.seed_text(
        r#"{"app":{"launchAtStartup":false,"theme":"system","defaultTargetLanguage":"es","debounceMs":400,
            "historyEnabled":true,"historyRetentionMode":"forever",
            "shortcuts":{"quickTranslate":"CommandOrControl+C+C","openMain":"CommandOrControl+Shift+T","quickTranslateEnabled":true},
            "advanced":{"requestTimeoutMs":20000},"activeProvider":"google"}}"#,
    );
    let snapshot = fixture.get();
    assert_eq!(
        snapshot.app.active_provider.provider_id.as_deref(),
        Some("google")
    );
    assert_eq!(snapshot.app.debounce_ms, 400);
    assert_eq!(snapshot.app.default_target_language.as_deref(), Some("es"));
    assert_eq!(snapshot.app.advanced.request_timeout_ms, 20_000);
    assert!(snapshot.app.show_tray);
    assert_eq!(snapshot.app.close_behavior, CloseBehavior::Ask);
    assert_eq!(snapshot.app.target_history, Vec::<String>::new());
    assert!(!fixture.quarantined());
}

#[test]
fn real_old_file_missing_sections_loads_with_defaults() {
    let fixture = Fixture::new();
    fixture.seed_text(
        r#"{"app":{"activeProvider":"libretranslate","targetHistory":["fr","de"],"theme":"dark","shortcuts":{"quickTranslate":"Ctrl+Shift+X","openMain":"Ctrl+T","quickTranslateEnabled":true}},"extra":{"a":1}}"#,
    );
    let snapshot = fixture.get();
    assert_eq!(
        snapshot.app.active_provider.provider_id.as_deref(),
        Some("libretranslate")
    );
    assert_eq!(snapshot.app.theme, Theme::Dark);
    assert_eq!(
        snapshot.app.target_history,
        ["fr", "de"].map(str::to_owned).to_vec()
    );
    assert_eq!(snapshot.app.debounce_ms, 350);
    let providers = snapshot_json(&snapshot)["providers"].clone();
    assert_eq!(
        providers["libretranslate"]["endpoint"],
        json!("https://libretranslate.com")
    );
    assert!(!fixture.quarantined());
}

#[test]
fn wrong_type_for_every_known_field_falls_back_field_by_field() {
    let fixture = Fixture::new();
    let mut file = default_file();
    file["schemaVersion"] = json!("one");
    file["app"]["launchAtStartup"] = json!("yes");
    file["app"]["theme"] = json!(7);
    file["app"]["defaultTargetLanguage"] = json!(5);
    file["app"]["debounceMs"] = json!(-3);
    file["app"]["historyEnabled"] = json!(null);
    file["app"]["historyRetentionMode"] = json!("monthly");
    file["app"]["showTray"] = json!(1);
    file["app"]["closeBehavior"] = json!([]);
    file["app"]["shortcuts"] = json!("none");
    file["app"]["advanced"] = json!(true);
    file["app"]["activeProvider"] = json!(7);
    file["app"]["targetHistory"] = json!("fr");
    file["providers"]["google"] = json!("on");
    fixture.seed(&file);
    let snapshot = fixture.get();
    let app = &snapshot.app;
    assert!(!app.launch_at_startup);
    assert_eq!(app.theme, Theme::System);
    assert!(app.default_target_language.is_none());
    assert_eq!(app.debounce_ms, 350);
    assert!(app.history_enabled);
    assert_eq!(app.history_retention_mode, HistoryRetentionMode::Forever);
    assert!(app.show_tray);
    assert_eq!(app.close_behavior, CloseBehavior::Ask);
    assert_eq!(app.shortcuts.open_main, "CommandOrControl+Shift+T");
    assert_eq!(app.advanced.request_timeout_ms, 15_000);
    assert!(app.active_provider.provider_id.is_none());
    assert_eq!(app.target_history, Vec::<String>::new());
    assert!(!fixture.quarantined());
    assert_eq!(fixture.block(), None);
}

#[test]
fn out_of_range_milliseconds_load_their_defaults() {
    let fixture = Fixture::new();
    let mut file = default_file();
    file["app"]["debounceMs"] = json!(5001);
    file["app"]["advanced"]["requestTimeoutMs"] = json!(0);
    file["providers"]["libretranslate"]["requestTimeoutMs"] = json!(-2);
    fixture.seed(&file);
    let snapshot = fixture.get();
    assert_eq!(snapshot.app.debounce_ms, 350);
    assert_eq!(snapshot.app.advanced.request_timeout_ms, 15_000);
    assert_eq!(
        snapshot.providers["libretranslate"]["requestTimeoutMs"],
        json!(15_000)
    );
}

#[test]
fn older_schema_version_loads_and_the_next_save_writes_the_current_one() {
    let fixture = Fixture::new();
    let mut file = default_file();
    file["schemaVersion"] = json!(0);
    fixture.seed(&file);
    assert_eq!(fixture.get().app.debounce_ms, 350);
    assert!(fixture.block().is_none());
    fixture
        .update(json!({"app": {"theme": "dark"}}))
        .expect("writable");
    assert!(fixture.read_text().contains("\"schemaVersion\": 1"));
}

#[test]
fn missing_schema_version_backfills_on_the_next_save() {
    let fixture = Fixture::new();
    let mut file = default_file();
    file.as_object_mut().expect("map").remove("schemaVersion");
    fixture.seed(&file);
    assert_eq!(fixture.get().app.debounce_ms, 350);
    fixture
        .update(json!({"app": {"debounceMs": 700}}))
        .expect("writable");
    let written: serde_json::Value =
        serde_json::from_str(&fixture.read_text()).expect("written json");
    assert_eq!(written["schemaVersion"], json!(1));
    assert_eq!(written["app"]["debounceMs"], json!(700));
}

#[test]
fn target_history_loads_strings_only_deduped_and_capped() {
    let fixture = Fixture::new();
    let mut file = default_file();
    file["app"]["targetHistory"] = json!(["a", "b", "c", "d", "e", "f"]);
    fixture.seed(&file);
    assert_eq!(
        fixture.get().app.target_history,
        ["a", "b", "c", "d", "e"].map(str::to_owned).to_vec()
    );
    let mut file = default_file();
    file["app"]["targetHistory"] =
        json!(["fr", 7, "", "de", "fr", null, [], "es", "it", "pt", "nl"]);
    fixture.seed(&file);
    let snapshot = fixture.get();
    assert_eq!(
        snapshot.app.target_history,
        ["fr", "de", "es", "it", "pt"].map(str::to_owned).to_vec()
    );
    assert!(!fixture.quarantined());
}

#[test]
fn a_wrong_type_inside_a_nested_section_keeps_its_neighbours() {
    let fixture = Fixture::new();
    let mut file = default_file();
    file["app"]["theme"] = json!("dark");
    file["app"]["shortcuts"]["quickTranslate"] = json!("C+C");
    file["app"]["shortcuts"]["openMain"] = json!("Ctrl+T");
    file["app"]["shortcuts"]["quickTranslateEnabled"] = json!(false);
    file["app"]["advanced"]["requestTimeoutMs"] = json!("slow");
    file["app"]["activeProvider"]["providerId"] = json!(true);
    file["app"]["activeProvider"]["sourceSelection"] = json!({"mode": "explicit", "code": "en"});
    file["app"]["activeProvider"]["targetLanguage"] = json!("fr");
    file["providers"]["google"]["enabled"] = json!(true);
    file["providers"]["google"]["authMode"] = json!("oauth");
    file["providers"]["google"]["projectId"] = json!("keep-me");
    file["providers"]["google"]["requestTimeoutMs"] = json!(-2);
    file["providers"]["libretranslate"]["endpoint"] = json!("ftp://nope.example");
    file["providers"]["libretranslate"]["allowSelfSignedTls"] = json!(true);
    fixture.seed(&file);
    let snapshot = fixture.get();
    assert_eq!(snapshot.app.theme, Theme::Dark);
    assert_eq!(
        snapshot.app.shortcuts.quick_translate,
        "CommandOrControl+C+C"
    );
    assert_eq!(snapshot.app.shortcuts.open_main, "Ctrl+T");
    assert!(!snapshot.app.shortcuts.quick_translate_enabled);
    assert_eq!(snapshot.app.advanced.request_timeout_ms, 15_000);
    assert!(snapshot.app.active_provider.provider_id.is_none());
    assert_eq!(
        snapshot.app.active_provider.source_selection,
        opentranslate_core::types::translation::SourceLanguageSelection::Explicit {
            code: "en".to_owned()
        }
    );
    assert_eq!(
        snapshot.app.active_provider.target_language.as_deref(),
        Some("fr")
    );
    let providers = snapshot_json(&snapshot);
    assert_eq!(providers["providers"]["google"]["enabled"], json!(true));
    assert_eq!(
        providers["providers"]["google"]["authMode"],
        json!("service-account")
    );
    assert_eq!(
        providers["providers"]["google"]["projectId"],
        json!("keep-me")
    );
    assert_eq!(
        providers["providers"]["google"]["requestTimeoutMs"],
        json!(15_000)
    );
    assert_eq!(
        providers["providers"]["libretranslate"]["endpoint"],
        json!("ftp://nope.example"),
        "a saved endpoint text is kept as saved; only building the adapter refuses it"
    );
    assert_eq!(
        providers["providers"]["libretranslate"]["allowSelfSignedTls"],
        json!(true)
    );
}
