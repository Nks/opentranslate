mod settings_common;

use opentranslate_core::types::settings::{
    ActiveProviderSelection, AdvancedSettings, CloseBehavior, CredentialProfile, GoogleAuthMode,
    GoogleEdition, GoogleSettings, HistoryRetentionMode, LibreSettings, PickFileResponse,
    PickFileValidation, SettingsPatch, SettingsSnapshot, ShortcutsSettings, Theme,
};
use opentranslate_core::types::translation::SourceLanguageSelection;
use serde_json::{Value, json};
use settings_common::{assert_round_trips, snapshot_json};

#[test]
fn missing_fields_take_their_typed_defaults() {
    let snapshot: SettingsSnapshot = serde_json::from_str(
        r#"{"app":{"theme":"dark","debounceMs":600,"targetHistory":["fr"]},"providers":{}}"#,
    )
    .expect("partial snapshot");
    let app = snapshot.app;
    assert_eq!(app.theme, Theme::Dark);
    assert_eq!(app.debounce_ms, 600);
    assert_eq!(app.history_retention_mode, HistoryRetentionMode::Forever);
    assert_eq!(app.close_behavior, CloseBehavior::Ask);
    assert!(app.default_target_language.is_none());
    assert!(app.show_tray);
    assert!(app.history_enabled);
    assert_eq!(app.target_history, ["fr"].map(str::to_owned).to_vec());
    assert_eq!(app.advanced.request_timeout_ms, 15_000);
    assert_eq!(app.shortcuts.open_main, "CommandOrControl+Shift+T");
    assert_eq!(
        app.active_provider.source_selection,
        SourceLanguageSelection::Auto
    );
}

#[test]
fn snapshot_round_trips_app_and_provider_slices() {
    let snapshot: SettingsSnapshot = serde_json::from_str(
        r#"{"app":{"launchAtStartup":true,"theme":"dark","debounceMs":600,"historyEnabled":false,
            "historyRetentionMode":"last-100-entries","showTray":false,"closeBehavior":"quit",
            "shortcuts":{"quickTranslate":"Ctrl+Shift+X","openMain":"Ctrl+T","quickTranslateEnabled":false},
            "advanced":{"requestTimeoutMs":30000},
            "activeProvider":{"providerId":"libretranslate","sourceSelection":{"mode":"explicit","code":"en"},"targetLanguage":"fr"},
            "targetHistory":["fr","de"]},
            "providers":{"google":{"enabled":true}},"writtenBy":"setup"}"#,
    )
    .expect("snapshot");
    assert_eq!(snapshot.app.debounce_ms, 600);
    assert_eq!(
        snapshot.app.active_provider.source_selection,
        SourceLanguageSelection::Explicit {
            code: "en".to_owned()
        }
    );
    assert_eq!(snapshot.providers["google"], json!({ "enabled": true }));
    let value = snapshot_json(&snapshot);
    assert_eq!(value["app"]["debounceMs"], json!(600));
    assert!(value.get("unknown").is_none());
    assert!(value.get("writtenBy").is_none());
}

#[test]
fn provider_structs_round_trip_their_written_field_names() {
    assert_round_trips::<GoogleSettings>(
        r#"{"enabled":true,"authMode":"api-key","projectId":"p","credentialsJsonPath":"/tmp/sa.json","apiKey":"k","edition":"advanced","location":"eu","requestTimeoutMs":25000}"#,
    );
    assert_round_trips::<LibreSettings>(
        r#"{"enabled":true,"endpoint":"http://localhost:5000","apiKey":null,"requestTimeoutMs":30000,"allowSelfSignedTls":true}"#,
    );
    assert_round_trips::<AdvancedSettings>(r#"{"requestTimeoutMs":15000}"#);
    assert_round_trips::<ShortcutsSettings>(
        r#"{"quickTranslate":"CommandOrControl+C+C","openMain":"CommandOrControl+Shift+T","quickTranslateEnabled":true}"#,
    );
    assert_round_trips::<ActiveProviderSelection>(
        r#"{"providerId":null,"sourceSelection":{"mode":"auto"},"targetLanguage":null}"#,
    );
    assert_eq!(
        serde_json::to_value(GoogleAuthMode::ApiKey).expect("serializable"),
        json!("api-key")
    );
    assert_eq!(
        serde_json::from_value::<GoogleEdition>(json!("advanced")).expect("edition"),
        GoogleEdition::Advanced
    );
}

#[test]
fn enum_spellings_stay_the_written_strings() {
    for (value, text) in [
        (&Theme::System, "\"system\""),
        (&Theme::Light, "\"light\""),
        (&Theme::Dark, "\"dark\""),
    ] {
        assert_eq!(serde_json::to_string(value).expect("serializable"), text);
        assert_eq!(&serde_json::from_str::<Theme>(text).expect("theme"), value);
    }
    for (value, text) in [
        (&HistoryRetentionMode::Forever, "\"forever\""),
        (&HistoryRetentionMode::Last30Days, "\"last-30-days\""),
        (
            &HistoryRetentionMode::Last100Entries,
            "\"last-100-entries\"",
        ),
    ] {
        assert_eq!(serde_json::to_string(value).expect("serializable"), text);
        assert_eq!(
            &serde_json::from_str::<HistoryRetentionMode>(text).expect("mode"),
            value
        );
    }
    for (value, text) in [
        (&CloseBehavior::Ask, "\"ask\""),
        (&CloseBehavior::Hide, "\"hide\""),
        (&CloseBehavior::Quit, "\"quit\""),
    ] {
        assert_eq!(serde_json::to_string(value).expect("serializable"), text);
        assert_eq!(
            &serde_json::from_str::<CloseBehavior>(text).expect("behavior"),
            value
        );
    }
    let text = "\"google-service-account\"";
    assert_eq!(
        serde_json::to_string(&CredentialProfile::GoogleServiceAccount).expect("serializable"),
        text
    );
}

#[test]
fn settings_patch_keeps_raw_values_and_omits_absent_keys() {
    let patch: SettingsPatch =
        serde_json::from_str(r#"{"app":{"debounceMs":600}}"#).expect("patch");
    assert_eq!(patch.app, Some(serde_json::json!({ "debounceMs": 600 })));
    assert_eq!(patch.providers, None);
    let empty: SettingsPatch = serde_json::from_str("{}").expect("empty");
    assert!(empty.app.is_none() && empty.providers.is_none());
    let with_providers: SettingsPatch =
        serde_json::from_str(r#"{"providers":{"libretranslate":{"enabled":true}}}"#)
            .expect("patch");
    assert!(with_providers.app.is_none());
    assert_eq!(
        with_providers.providers.unwrap()["libretranslate"],
        serde_json::json!({ "enabled": true })
    );
    for loose in [
        r#"{"providers":[]}"#,
        r#"{"providers":null}"#,
        r#"{"providers":42}"#,
        r#"{"providers":"google"}"#,
    ] {
        assert_round_trips::<SettingsPatch>(loose);
    }
    let null_providers: SettingsPatch =
        serde_json::from_str(r#"{"providers":null}"#).expect("patch");
    assert_eq!(null_providers.providers, Some(Value::Null));
}

#[test]
fn debug_output_never_shows_a_stored_api_key() {
    let google = GoogleSettings {
        enabled: true,
        auth_mode: GoogleAuthMode::ApiKey,
        project_id: "keep-me".to_owned(),
        credentials_json_path: String::new(),
        api_key: Some("zv-top-secret-value".to_owned()),
        edition: GoogleEdition::Advanced,
        location: None,
        request_timeout_ms: 25_000,
    };
    let text = format!("{google:?}");
    assert!(!text.contains("zv-top-secret-value"), "{text}");
    assert!(text.contains("[redacted]"), "{text}");
    assert!(text.contains("keep-me"), "{text}");
    let libre = LibreSettings {
        enabled: true,
        endpoint: "https://x.example".to_owned(),
        api_key: Some("zv-top-secret-value".to_owned()),
        request_timeout_ms: 30_000,
        allow_self_signed_tls: true,
    };
    let text = format!("{libre:?}");
    assert!(!text.contains("zv-top-secret-value"), "{text}");
    assert!(text.contains("[redacted]"), "{text}");
    assert!(text.contains("https://x.example"), "{text}");
    let cleared = LibreSettings {
        api_key: None,
        ..libre
    };
    assert!(!format!("{cleared:?}").contains("[redacted]"));
}

#[test]
fn pick_file_states_round_trip() {
    let cancel: PickFileResponse = serde_json::from_str(r#"{"filePath":null}"#).expect("cancel");
    assert_eq!(cancel.file_path, None);
    assert!(cancel.validation.is_none());
    assert_eq!(
        serde_json::to_string(&cancel).expect("serializable"),
        "{\"filePath\":null}"
    );
    assert_round_trips::<PickFileResponse>(
        r#"{"filePath":"/tmp/sa.json","validation":{"ok":true}}"#,
    );
    assert_round_trips::<PickFileResponse>(
        r#"{"filePath":"/tmp/big.json","validation":{"ok":false,"error":"too-large"}}"#,
    );
    let ok: PickFileValidation = serde_json::from_str(r#"{"ok":true}"#).expect("ok");
    assert_eq!(
        serde_json::to_string(&ok).expect("serializable"),
        "{\"ok\":true}"
    );
}
