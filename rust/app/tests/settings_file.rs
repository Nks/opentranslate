use opentranslate_core::types::js_number::JsNumber;
use opentranslate_core::types::settings::SettingsFile;
use serde_json::Value;

const APP_AND_PROVIDERS: &str = r#""app":{"launchAtStartup":false,"theme":"system","defaultTargetLanguage":null,"debounceMs":350,"historyEnabled":true,"historyRetentionMode":"forever","showTray":true,"closeBehavior":"ask","shortcuts":{"quickTranslate":"CommandOrControl+C+C","openMain":"CommandOrControl+Shift+T","quickTranslateEnabled":true},"advanced":{"requestTimeoutMs":15000},"activeProvider":{"providerId":null,"sourceSelection":{"mode":"auto"},"targetLanguage":null},"targetHistory":[]},"providers":{"google":{"enabled":false},"libretranslate":{"enabled":true,"endpoint":"https://libretranslate.com"}}"#;

fn round_tripped(text: &str) -> SettingsFile {
    let original: Value = serde_json::from_str(text).unwrap();
    let parsed: SettingsFile = serde_json::from_value(original.clone()).unwrap();
    assert_eq!(serde_json::to_value(&parsed).unwrap(), original);
    parsed
}

#[test]
fn settings_file_round_trips_disk_shape_with_schema_version() {
    let disk = format!(r#"{{"schemaVersion":1,{APP_AND_PROVIDERS}}}"#);
    let file = round_tripped(&disk);
    assert_eq!(file.schema_version, Some(JsNumber::new(1.0)));
    assert_eq!(file.providers["google"]["enabled"], Value::Bool(false));
    assert_eq!(serde_json::to_string(&file).unwrap(), disk);
    assert!(file.unknown.is_empty());
}

#[test]
fn settings_file_round_trips_legacy_shape_without_schema_version() {
    let legacy = format!(r"{{{APP_AND_PROVIDERS}}}");
    let file = round_tripped(&legacy);
    assert_eq!(file.schema_version, None);
    let text = serde_json::to_string(&file).unwrap();
    assert_eq!(text, legacy);
    assert!(!text.contains("schemaVersion"));
}

#[test]
fn settings_file_round_trips_unknown_top_level_keys() {
    let with_extra = format!(r#"{{"schemaVersion":1,{APP_AND_PROVIDERS},"writtenBy":"setup"}}"#);
    let file = round_tripped(&with_extra);
    assert_eq!(file.unknown["writtenBy"], Value::String("setup".into()));
    assert_eq!(serde_json::to_string(&file).unwrap(), with_extra);
}
