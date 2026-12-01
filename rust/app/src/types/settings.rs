use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::types::js_number::JsNumber;
use crate::types::translation::SourceLanguageSelection;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub launch_at_startup: bool,
    pub theme: Theme,
    pub default_target_language: Option<String>,
    pub debounce_ms: JsNumber,
    pub history_enabled: bool,
    pub history_retention_mode: HistoryRetentionMode,
    pub show_tray: bool,
    pub close_behavior: CloseBehavior,
    pub shortcuts: ShortcutsSettings,
    pub advanced: AdvancedSettings,
    pub active_provider: ActiveProviderSelection,
    pub target_history: Vec<String>,
    #[serde(flatten)]
    pub unknown: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ShortcutsSettings {
    pub quick_translate: String,
    pub open_main: String,
    pub quick_translate_enabled: bool,
    #[serde(flatten)]
    pub unknown: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct AdvancedSettings {
    pub request_timeout_ms: JsNumber,
    #[serde(flatten)]
    pub unknown: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ActiveProviderSelection {
    pub provider_id: Option<String>,
    pub source_selection: SourceLanguageSelection,
    pub target_language: Option<String>,
    #[serde(flatten)]
    pub unknown: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SettingsFile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schema_version: Option<JsNumber>,
    pub app: AppSettings,
    pub providers: Map<String, Value>,
    #[serde(flatten)]
    pub unknown: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SettingsSnapshot {
    pub app: AppSettings,
    pub providers: Map<String, Value>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct SettingsPatch {
    #[serde(
        default,
        deserialize_with = "crate::types::deserialize_present_value",
        skip_serializing_if = "Option::is_none"
    )]
    pub app: Option<Value>,
    #[serde(
        default,
        deserialize_with = "crate::types::deserialize_present_value",
        skip_serializing_if = "Option::is_none"
    )]
    pub providers: Option<Value>,
}

#[cfg_attr(feature = "ffi", derive(uniffi::Enum))]
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    #[serde(rename = "system")]
    System,
    #[serde(rename = "light")]
    Light,
    #[serde(rename = "dark")]
    Dark,
}

#[cfg_attr(feature = "ffi", derive(uniffi::Enum))]
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum HistoryRetentionMode {
    #[serde(rename = "forever")]
    Forever,
    #[serde(rename = "last-30-days")]
    Last30Days,
    #[serde(rename = "last-100-entries")]
    Last100Entries,
}

#[cfg_attr(feature = "ffi", derive(uniffi::Enum))]
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseBehavior {
    #[serde(rename = "ask")]
    Ask,
    #[serde(rename = "hide")]
    Hide,
    #[serde(rename = "quit")]
    Quit,
}

#[cfg_attr(feature = "ffi", derive(uniffi::Enum))]
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum CredentialProfile {
    #[serde(rename = "google-service-account")]
    GoogleServiceAccount,
}

#[cfg_attr(feature = "ffi", derive(uniffi::Record))]
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PickFileResponse {
    pub file_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub validation: Option<PickFileValidation>,
}

#[cfg_attr(feature = "ffi", derive(uniffi::Record))]
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PickFileValidation {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::{
        ActiveProviderSelection, AdvancedSettings, AppSettings, CloseBehavior, CredentialProfile,
        HistoryRetentionMode, PickFileResponse, PickFileValidation, SettingsPatch,
        SettingsSnapshot, ShortcutsSettings, Theme,
    };
    use crate::types::test_support::assert_round_trips;
    use serde_json::Value;

    const IPC_STORAGE_50_98_DEFAULT_APP_AND_PROVIDERS: &str = r#"{
      "app": {
        "launchAtStartup": false, "theme": "system", "defaultTargetLanguage": null, "debounceMs": 350,
        "historyEnabled": true, "historyRetentionMode": "forever", "showTray": true, "closeBehavior": "ask",
        "shortcuts": { "quickTranslate": "CommandOrControl+C+C", "openMain": "CommandOrControl+Shift+T", "quickTranslateEnabled": true, "betaChord": "Cmd+Shift+X" },
        "advanced": { "requestTimeoutMs": 15000, "logLevel": "debug" },
        "activeProvider": { "providerId": null, "sourceSelection": { "mode": "auto" }, "targetLanguage": null, "legacyPane": 2 },
        "targetHistory": []
      },
      "providers": {
        "google": { "enabled": false, "authMode": "service-account", "projectId": "", "credentialsJsonPath": "", "apiKey": null, "edition": "basic", "location": null, "requestTimeoutMs": 15000 },
        "libretranslate": { "enabled": false, "endpoint": "https://libretranslate.com", "apiKey": null,
          "requestTimeoutMs": 15000, "allowSelfSignedTls": false }
      }
    }"#;

    #[test]
    fn settings_snapshot_round_trips_ipc_storage_50_98() {
        assert_round_trips::<SettingsSnapshot>(IPC_STORAGE_50_98_DEFAULT_APP_AND_PROVIDERS);
        assert_round_trips::<ShortcutsSettings>(
            r#"{"quickTranslate":"CommandOrControl+C+C","openMain":"CommandOrControl+Shift+T","quickTranslateEnabled":true,"betaChord":"Cmd+Shift+X"}"#,
        );
        assert_round_trips::<AdvancedSettings>(r#"{"requestTimeoutMs":15000,"logLevel":"debug"}"#);
        assert_round_trips::<ActiveProviderSelection>(
            r#"{"providerId":null,"sourceSelection":{"mode":"auto"},"targetLanguage":null,"legacyPane":2}"#,
        );
    }

    #[test]
    fn app_settings_keep_unknown_keys_and_raw_target_history_ipc_storage_742_745() {
        assert_round_trips::<AppSettings>(
            r#"{
          "launchAtStartup": false, "theme": "dark", "defaultTargetLanguage": "es", "debounceMs": 600.5,
          "historyEnabled": false, "historyRetentionMode": "last-30-days", "showTray": false, "closeBehavior": "quit",
          "shortcuts": { "quickTranslate": "CmdOrCtrl+C+C", "openMain": "Ctrl+Shift+T", "quickTranslateEnabled": false, "pending": false },
          "advanced": { "requestTimeoutMs": 30000, "traceId": null }, "targetHistory": ["fr", "de", "fr"], "experimentalPane": true,
          "activeProvider": { "providerId": "libretranslate", "sourceSelection": { "mode": "explicit", "code": "en" }, "targetLanguage": "fr", "draftTarget": "de" }
        }"#,
        );
        let snapshot: SettingsSnapshot =
            serde_json::from_str(IPC_STORAGE_50_98_DEFAULT_APP_AND_PROVIDERS).unwrap();
        let text = serde_json::to_string(&snapshot).unwrap();
        assert!(!text.contains("schemaVersion"));
        assert!(text.contains("\"debounceMs\":350,"));
        assert!(text.contains("\"betaChord\""));
    }

    #[test]
    fn theme_spellings_ipc_storage_125() {
        let cases = [
            (&Theme::System, "\"system\""),
            (&Theme::Light, "\"light\""),
            (&Theme::Dark, "\"dark\""),
        ];
        for (value, text) in cases {
            assert_eq!(serde_json::to_string(value).unwrap(), text);
            assert_eq!(&serde_json::from_str::<Theme>(text).unwrap(), value);
        }
    }

    #[test]
    fn history_retention_mode_spellings_ipc_storage_129() {
        let cases = [
            (&HistoryRetentionMode::Forever, "\"forever\""),
            (&HistoryRetentionMode::Last30Days, "\"last-30-days\""),
            (
                &HistoryRetentionMode::Last100Entries,
                "\"last-100-entries\"",
            ),
        ];
        for (value, text) in cases {
            assert_eq!(serde_json::to_string(value).unwrap(), text);
            assert_eq!(
                &serde_json::from_str::<HistoryRetentionMode>(text).unwrap(),
                value
            );
        }
    }

    #[test]
    fn close_behavior_spellings_ipc_storage_131() {
        let cases = [
            (&CloseBehavior::Ask, "\"ask\""),
            (&CloseBehavior::Hide, "\"hide\""),
            (&CloseBehavior::Quit, "\"quit\""),
        ];
        for (value, text) in cases {
            assert_eq!(serde_json::to_string(value).unwrap(), text);
            assert_eq!(&serde_json::from_str::<CloseBehavior>(text).unwrap(), value);
        }
    }

    #[test]
    fn credential_profile_spelling_ipc_storage_503() {
        let text = "\"google-service-account\"";
        let value = CredentialProfile::GoogleServiceAccount;
        assert_eq!(serde_json::to_string(&value).unwrap(), text);
        assert_eq!(
            &serde_json::from_str::<CredentialProfile>(text).unwrap(),
            &value
        );
    }

    #[test]
    fn settings_patch_keeps_raw_values_and_omits_absent_keys_contract_493() {
        let patch: SettingsPatch = serde_json::from_str(r#"{"app":{"debounceMs":600}}"#).unwrap();
        assert_eq!(patch.app, Some(serde_json::json!({ "debounceMs": 600 })));
        assert_eq!(patch.providers, None);
        let empty: SettingsPatch = serde_json::from_str("{}").unwrap();
        assert!(empty.app.is_none() && empty.providers.is_none());
        let with_providers: SettingsPatch =
            serde_json::from_str(r#"{"providers":{"libretranslate":{"enabled":true}}}"#).unwrap();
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
        let null_providers: SettingsPatch = serde_json::from_str(r#"{"providers":null}"#).unwrap();
        assert_eq!(null_providers.providers, Some(Value::Null));
    }

    #[test]
    fn pick_file_states_round_trip_ipc_storage_510_516() {
        let cancel: PickFileResponse = serde_json::from_str(r#"{"filePath":null}"#).unwrap();
        assert_eq!(cancel.file_path, None);
        assert!(cancel.validation.is_none());
        assert_eq!(
            serde_json::to_string(&cancel).unwrap(),
            "{\"filePath\":null}"
        );
        assert_round_trips::<PickFileResponse>(
            r#"{"filePath":"/tmp/sa.json","validation":{"ok":true}}"#,
        );
        assert_round_trips::<PickFileResponse>(
            r#"{"filePath":"/tmp/big.json","validation":{"ok":false,"error":"too-large"}}"#,
        );
        let ok: PickFileValidation = serde_json::from_str(r#"{"ok":true}"#).unwrap();
        assert_eq!(serde_json::to_string(&ok).unwrap(), "{\"ok\":true}");
    }
}
