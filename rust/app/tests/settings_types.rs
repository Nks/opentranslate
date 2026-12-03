mod settings_common;

use opentranslate_core::types::providers::ProviderValue;
use opentranslate_core::types::settings::{
    ActiveProviderSelection, AdvancedPatch, AdvancedSettings, ClearableText, CloseBehavior,
    CredentialProfile, GoogleAuthMode, GoogleEdition, GoogleSettings, HistoryRetentionMode,
    LibreSettings, PickFileResponse, PickFileValidation, SettingsPatch, SettingsSnapshot,
    ShortcutsSettings, Theme,
};
use opentranslate_core::types::translation::SourceLanguageSelection;
use serde_json::json;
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
    assert!(snapshot.providers.google.enabled);
    assert!(!snapshot.providers.libretranslate.enabled);
    let value = snapshot_json(&snapshot);
    assert_eq!(value["app"]["debounceMs"], json!(600));
    assert!(value.get("unknown").is_none());
    assert!(value.get("writtenBy").is_none());
    assert_eq!(value["providers"]["google"]["enabled"], json!(true));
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
fn settings_patch_deserializes_absent_sections_as_no_change() {
    let patch: SettingsPatch =
        serde_json::from_str(r#"{"app":{"debounceMs":600}}"#).expect("patch");
    let app = patch.app.expect("app patch");
    assert_eq!(app.debounce_ms, Some(600));
    assert!(app.theme.is_none());
    assert!(patch.providers.is_empty());
    let empty: SettingsPatch = serde_json::from_str("{}").expect("empty");
    assert!(empty.app.is_none() && empty.providers.is_empty());
}

#[test]
fn settings_patch_deserializes_provider_slices_into_typed_values() {
    let patch: SettingsPatch =
        serde_json::from_str(r#"{"providers":{"libretranslate":{"enabled":true,"endpoint":"https://x.example","requestTimeoutMs":20000,"apiKey":null,"beta":"on"}}}"#)
            .expect("patch");
    let slice = &patch.providers["libretranslate"];
    assert_eq!(slice.values.len(), 5);
    assert_eq!(
        slice.values["enabled"],
        ProviderValue::Boolean { value: true }
    );
    assert_eq!(
        slice.values["endpoint"],
        ProviderValue::Text {
            text: "https://x.example".to_owned()
        }
    );
    assert_eq!(
        slice.values["requestTimeoutMs"],
        ProviderValue::from(20_000_u32)
    );
    assert_eq!(slice.values["apiKey"], ProviderValue::Clear);
    assert_eq!(slice.values["beta"], ProviderValue::text("on"));
    assert!(patch.app.is_none());
}

#[test]
fn settings_patch_keeps_app_values_in_their_real_types() {
    let patch: SettingsPatch = serde_json::from_str(
        r#"{"app":{"theme":"dark","historyEnabled":false,"shortcuts":{"quickTranslate":"Ctrl+Shift+X"},"advanced":{"requestTimeoutMs":30000},"activeProvider":{"providerId":"libretranslate","sourceSelection":{"mode":"auto"},"targetLanguage":null},"targetHistory":["fr"]}}"#,
    )
    .expect("patch");
    let app = patch.app.expect("app patch");
    assert_eq!(app.theme, Some(Theme::Dark));
    assert_eq!(app.history_enabled, Some(false));
    assert_eq!(
        app.advanced,
        Some(AdvancedPatch {
            request_timeout_ms: Some(30_000)
        })
    );
    assert_eq!(
        app.active_provider
            .expect("active provider patch")
            .target_language,
        ClearableText::Clear
    );
    assert_eq!(app.target_history, Some(vec!["fr".to_owned()]));
}

#[test]
fn settings_patch_rejects_values_that_are_not_their_types() {
    for loose in [
        r#"{"providers":[]}"#,
        r#"{"providers":42}"#,
        r#"{"providers":"google"}"#,
        r#"{"app":"xy"}"#,
        r#"{"app":42}"#,
        r#"{"app":[1]}"#,
        r#"{"app":{"theme":"neon"}}"#,
        r#"{"app":{"debounceMs":600.5}}"#,
        r#"{"app":{"debounceMs":-42}}"#,
        r#"{"app":{"launchAtStartup":"yes"}}"#,
        r#"{"app":{"targetHistory":"fr"}}"#,
        r#"{"app":{"targetHistory":["a",42]},"providers":null}"#,
        r#"{"app":{},"providers":{"libretranslate":{"enabled":true,"requestTimeoutMs":-1}}}"#,
    ] {
        assert!(
            serde_json::from_str::<SettingsPatch>(loose).is_err(),
            "case: {loose}"
        );
    }
}

#[test]
fn provider_values_have_the_json_wire_forms_the_runner_reads_back() {
    let cases = [
        (ProviderValue::from(true), json!(true)),
        (
            ProviderValue::text("https://x.example"),
            json!("https://x.example"),
        ),
        (ProviderValue::from(20_000_u32), json!(20_000)),
        (ProviderValue::Clear, json!(null)),
    ];
    for (value, wire) in cases {
        assert_eq!(
            serde_json::to_value(&value).expect("serializable"),
            wire,
            "wire form of {value:?}"
        );
        assert_eq!(
            serde_json::from_value::<ProviderValue>(wire.clone()).expect("parses"),
            value
        );
    }
    assert!(serde_json::from_value::<ProviderValue>(json!(4_294_967_296_u64)).is_err());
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
