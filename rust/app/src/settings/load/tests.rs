use super::{file_from_root, parse_root, raw_schema_version};
use crate::settings::accelerator::SettingsPlatform;
use crate::types::settings::{
    CloseBehavior, GoogleAuthMode, GoogleEdition, HistoryRetentionMode, SettingsFile, Theme,
};
use crate::types::translation::SourceLanguageSelection;
use serde_json::Value;

fn loaded(text: &str) -> SettingsFile {
    let root = parse_root(text.as_bytes()).expect("object root");
    file_from_root(&root, SettingsPlatform::Linux)
}

#[test]
fn non_object_and_undecodable_roots_are_rejected_for_quarantine() {
    assert!(parse_root(b"[1,2]").is_none());
    assert!(parse_root(b"\"text\"").is_none());
    assert!(parse_root(b"{ not json").is_none());
    assert!(parse_root(b"null").is_none());
    assert!(parse_root(&[b'{', b'"', b'a', b'"', b':', 0xFF, b']']).is_none());
    assert!(parse_root(br#"{"app":5,"providers":{}}"#).is_none());
    assert!(parse_root(br#"{"app":[],"providers":{}}"#).is_none());
    assert!(parse_root(br#"{"providers":"google"}"#).is_none());
    assert!(parse_root(br#"{"providers":null,"app":{}}"#).is_none());
    assert!(parse_root(br#"{"app":{},"providers":{}}"#).is_some());
    assert!(parse_root(br#"{"app":{}}"#).is_some());
    assert!(parse_root(br#"{"providers":{}}"#).is_some());
}

#[test]
fn wrong_fields_fall_back_field_by_field_and_keep_the_others() {
    let file = loaded(
        r#"{"schemaVersion":1,"app":{"theme":"neon","debounceMs":"x","historyEnabled":false,
            "targetHistory":7,"closeBehavior":42,"advanced":{"requestTimeoutMs":-1}},"providers":{"google":5}}"#,
    );
    assert_eq!(file.app.theme, Theme::System);
    assert_eq!(file.app.debounce_ms, 350);
    assert!(!file.app.history_enabled);
    assert_eq!(file.app.target_history, Vec::<String>::new());
    assert_eq!(file.app.close_behavior, CloseBehavior::Ask);
    assert_eq!(file.app.advanced.request_timeout_ms, 15_000);
    assert!(!file.providers.google.enabled);
}

#[test]
fn fractional_milliseconds_load_their_defaults() {
    let file = loaded(
        r#"{"app":{"debounceMs":600.5,"advanced":{"requestTimeoutMs":14999.4}},"providers":{"google":{"requestTimeoutMs":15000.6}}}"#,
    );
    assert_eq!(file.app.debounce_ms, 350);
    assert_eq!(file.app.advanced.request_timeout_ms, 15_000);
    assert_eq!(file.providers.google.request_timeout_ms, 15_000);
}

#[test]
fn out_of_range_milliseconds_fall_back_to_the_defaults() {
    let file = loaded(r#"{"app":{"debounceMs":5001,"advanced":{"requestTimeoutMs":0}}}"#);
    assert_eq!(file.app.debounce_ms, 350);
    assert_eq!(file.app.advanced.request_timeout_ms, 15_000);
}

#[test]
fn target_history_keeps_unique_non_empty_strings_up_to_the_cap() {
    let file = loaded(
        r#"{"app":{"targetHistory":["fr",42,"","de","fr","es","it","pt","nl",null,{"a":1},""]}}"#,
    );
    assert_eq!(
        file.app.target_history,
        ["fr", "de", "es", "it", "pt"].map(str::to_owned).to_vec()
    );
}

#[test]
fn legacy_string_active_provider_loads_as_the_selection_struct() {
    let file =
        loaded(r#"{"app":{"activeProvider":"google","showTray":null,"targetHistory":null}}"#);
    assert_eq!(
        file.app.active_provider.provider_id.as_deref(),
        Some("google")
    );
    assert_eq!(
        file.app.active_provider.source_selection,
        SourceLanguageSelection::Auto
    );
    assert!(file.app.show_tray);
    assert_eq!(file.app.target_history, Vec::<String>::new());
}

#[test]
fn legacy_missing_sections_load_with_typed_defaults() {
    let file = loaded(r#"{"app":{"activeProvider":"libretranslate"}}"#);
    assert_eq!(
        file.app.active_provider.provider_id.as_deref(),
        Some("libretranslate")
    );
    assert_eq!(
        file.app.history_retention_mode,
        HistoryRetentionMode::Forever
    );
    assert_eq!(file.schema_version, 1);
    assert_eq!(
        file.providers.google.auth_mode,
        GoogleAuthMode::ServiceAccount
    );
    assert_eq!(
        file.providers.libretranslate.endpoint,
        "https://libretranslate.com"
    );
}

#[test]
fn invalid_provider_fields_heal_field_by_field() {
    let file = loaded(
        r#"{"providers":{"libretranslate":{"enabled":true,"endpoint":"ftp://x","requestTimeoutMs":"x"},"google":{"edition":"pro","location":5}}}"#,
    );
    assert!(file.providers.libretranslate.enabled);
    assert_eq!(file.providers.libretranslate.endpoint, "ftp://x");
    assert_eq!(file.providers.libretranslate.request_timeout_ms, 15_000);
    assert_eq!(file.providers.google.edition, GoogleEdition::Basic);
    assert!(file.providers.google.location.is_none());
}

#[test]
fn an_inline_api_key_in_an_old_file_loads_as_nothing() {
    let file = loaded(
        r#"{"providers":{"google":{"enabled":true,"authMode":"api-key","apiKey":"old-inline-value"},"libretranslate":{"enabled":true,"endpoint":"http://x.example","apiKey":"old-inline-value"}}}"#,
    );
    assert!(file.providers.google.enabled);
    assert_eq!(file.providers.google.auth_mode, GoogleAuthMode::ApiKey);
    assert!(file.providers.libretranslate.enabled);
    assert_eq!(file.providers.libretranslate.endpoint, "http://x.example");
    let written = serde_json::to_string(&file).expect("serializable");
    assert!(
        !written.contains("apiKey") && !written.contains("api_key"),
        "the writer must drop the legacy key: {written}"
    );
}

#[test]
fn a_saved_endpoint_text_is_kept_as_saved_even_when_the_rule_refuses_it() {
    for saved in [
        "https://user@host.example",
        "https://x.example/api?timeout=5",
        "https://x.example/api#frag",
        "ftp://x",
        "not a url",
        "",
    ] {
        let file = loaded(&format!(
            r#"{{"providers":{{"libretranslate":{{"enabled":true,"endpoint":"{saved}"}}}}}}"#
        ));
        assert_eq!(
            file.providers.libretranslate.endpoint, saved,
            "case: {saved}"
        );
        assert!(file.providers.libretranslate.enabled, "case: {saved}");
    }
}

#[test]
fn a_non_text_endpoint_loads_the_default_and_disables_the_slice() {
    for value in ["5", "true", "[]", "{}", "null"] {
        let file = loaded(&format!(
            r#"{{"providers":{{"libretranslate":{{"enabled":true,"endpoint":{value}}}}}}}"#
        ));
        assert_eq!(
            file.providers.libretranslate.endpoint, "https://libretranslate.com",
            "case: {value}"
        );
        assert!(!file.providers.libretranslate.enabled, "case: {value}");
    }
}

#[test]
fn endpoint_text_is_trimmed_only_on_the_ends() {
    let file = loaded(r#"{"providers":{"libretranslate":{"endpoint":" https://x.example/\n"}}}"#);
    assert_eq!(file.providers.libretranslate.endpoint, "https://x.example/");
    let file = loaded(r#"{"providers":{"libretranslate":{"endpoint":"  ftp://a.example/\t "}}}"#);
    assert_eq!(file.providers.libretranslate.endpoint, "ftp://a.example/");
}

#[test]
fn bad_shortcuts_fall_back_field_by_field() {
    let file = loaded(
        r#"{"app":{"shortcuts":{"quickTranslate":"C+C","openMain":"Ctrl+T","quickTranslateEnabled":"yes","beta":1}}}"#,
    );
    assert_eq!(file.app.shortcuts.quick_translate, "CommandOrControl+C+C");
    assert_eq!(file.app.shortcuts.open_main, "Ctrl+T");
    assert!(file.app.shortcuts.quick_translate_enabled);
}

#[test]
fn schema_version_stays_readable_and_the_raw_number_drives_the_block() {
    let file = loaded(r#"{"schemaVersion":2,"app":{"theme":"dark"}}"#);
    assert_eq!(file.schema_version, 2);
    assert_eq!(file.app.theme, Theme::Dark);
    let root: Value = serde_json::from_str(r#"{"schemaVersion":2.0,"app":{}}"#).expect("json");
    assert_eq!(
        raw_schema_version(root.as_object().expect("map")),
        Some(2.0)
    );
}

#[test]
fn wrong_schema_version_falls_back_to_the_current_one() {
    assert_eq!(
        loaded(r#"{"schemaVersion":"x","app":{}}"#).schema_version,
        1
    );
    assert_eq!(
        loaded(r#"{"schemaVersion":"2","app":{}}"#).schema_version,
        1
    );
    assert_eq!(loaded(r#"{"schemaVersion":0,"app":{}}"#).schema_version, 1);
    assert_eq!(
        loaded(r#"{"schemaVersion":1.5,"app":{}}"#).schema_version,
        1
    );
    assert_eq!(loaded(r#"{"app":{}}"#).schema_version, 1);
}

#[test]
fn the_darwin_platform_validates_shortcuts_for_mac() {
    let root = parse_root(
        r#"{"app":{"shortcuts":{"quickTranslate":"Ctrl+Shift+X","openMain":"Ctrl+T"}}}"#.as_bytes(),
    )
    .expect("object root");
    let file = file_from_root(&root, SettingsPlatform::Darwin);
    assert_eq!(file.app.shortcuts.quick_translate, "Ctrl+Shift+X");
    let root =
        parse_root(r#"{"app":{"shortcuts":{"quickTranslate":"C+C"}}}"#.as_bytes()).expect("root");
    let file = file_from_root(&root, SettingsPlatform::Darwin);
    assert_eq!(file.app.shortcuts.quick_translate, "CommandOrControl+C+C");
}
