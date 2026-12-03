#![allow(dead_code)]

use opentranslate_core::error::CoreError;
use opentranslate_core::settings::{
    Clock, PathDataDir, SettingsPlatform, SettingsStore, SettingsWriteBlock,
};
use opentranslate_core::types::settings::{SettingsPatch, SettingsSnapshot};
use serde_json::Value;

pub struct FixedClock;

impl Clock for FixedClock {
    fn now_ms(&self) -> i64 {
        1_700_000_000_000
    }

    fn now_iso(&self) -> String {
        "2023-11-14T22:13:20.000Z".to_owned()
    }
}

pub const QUARANTINED_NAME: &str = "settings.json.corrupted-2023-11-14T22-13-20-000Z";

pub const DEFAULT_BYTES: &str = r#"{
  "schemaVersion": 1,
  "app": {
    "launchAtStartup": false,
    "theme": "system",
    "defaultTargetLanguage": null,
    "debounceMs": 350,
    "historyEnabled": true,
    "historyRetentionMode": "forever",
    "showTray": true,
    "closeBehavior": "ask",
    "shortcuts": {
      "quickTranslate": "CommandOrControl+C+C",
      "openMain": "CommandOrControl+Shift+T",
      "quickTranslateEnabled": true
    },
    "advanced": {
      "requestTimeoutMs": 15000
    },
    "activeProvider": {
      "providerId": null,
      "sourceSelection": {
        "mode": "auto"
      },
      "targetLanguage": null
    },
    "targetHistory": []
  },
  "providers": {
    "google": {
      "enabled": false,
      "authMode": "service-account",
      "projectId": "",
      "credentialsJsonPath": "",
      "apiKey": null,
      "edition": "basic",
      "location": null,
      "requestTimeoutMs": 15000
    },
    "libretranslate": {
      "enabled": false,
      "endpoint": "https://libretranslate.com",
      "apiKey": null,
      "requestTimeoutMs": 15000,
      "allowSelfSignedTls": false
    }
  }
}"#;

pub struct Fixture {
    _dir: tempfile::TempDir,
    pub root: std::path::PathBuf,
    pub store: SettingsStore,
}

impl Fixture {
    pub fn new() -> Self {
        Self::with_platform(SettingsPlatform::Linux)
    }

    pub fn with_platform(platform: SettingsPlatform) -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path().to_path_buf();
        let store = SettingsStore::new(
            Box::new(PathDataDir::new(&root)),
            Box::new(FixedClock),
            platform,
        );
        Self {
            _dir: dir,
            root,
            store,
        }
    }

    pub fn file_path(&self) -> std::path::PathBuf {
        self.root.join("settings.json")
    }

    pub fn file_path_text(&self) -> String {
        self.file_path().to_string_lossy().into_owned()
    }

    pub fn seed(&self, value: &Value) {
        std::fs::write(self.file_path(), serde_json::to_vec(value).expect("json")).expect("seed");
    }

    pub fn seed_text(&self, text: &str) {
        std::fs::write(self.file_path(), text).expect("seed");
    }

    pub fn read_text(&self) -> String {
        std::fs::read_to_string(self.file_path()).expect("file")
    }

    pub fn set_file_mode(&self, mode: u32) {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(self.file_path(), std::fs::Permissions::from_mode(mode))
            .expect("chmod");
    }

    pub fn file_mode(&self) -> u32 {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(self.file_path())
            .expect("stat")
            .permissions()
            .mode()
            & 0o777
    }

    pub fn set_dir_mode(&self, mode: u32) {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&self.root, std::fs::Permissions::from_mode(mode))
            .expect("chmod dir");
    }

    pub fn join(&self, name: &str) -> std::path::PathBuf {
        self.root.join(name)
    }

    pub fn exists(&self) -> bool {
        self.file_path().exists()
    }

    pub fn quarantined(&self) -> bool {
        self.root.join(QUARANTINED_NAME).exists()
    }

    pub fn quarantine_named(&self, suffix: &str) -> std::path::PathBuf {
        self.root.join(format!("{QUARANTINED_NAME}{suffix}"))
    }

    pub fn quarantine_text(&self, suffix: &str) -> String {
        std::fs::read_to_string(self.quarantine_named(suffix)).expect("quarantine copy")
    }

    pub fn entries(&self) -> Vec<String> {
        std::fs::read_dir(&self.root)
            .expect("dir")
            .map_while(Result::ok)
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect()
    }

    pub fn get(&self) -> SettingsSnapshot {
        self.store.settings_get().expect("get")
    }

    pub fn block(&self) -> Option<SettingsWriteBlock> {
        self.store.settings_write_block()
    }

    pub fn update(&self, patch: Value) -> Result<SettingsSnapshot, CoreError> {
        let parsed: SettingsPatch =
            serde_json::from_value(patch).map_err(|error| CoreError::InternalAppError {
                message: format!("Invalid settings patch shape: {error}"),
            })?;
        self.store.settings_update(&parsed)
    }

    pub fn reset(&self) -> Result<SettingsSnapshot, CoreError> {
        self.store.settings_reset()
    }
}

pub fn default_file() -> Value {
    serde_json::from_str(DEFAULT_BYTES).expect("default")
}

pub fn snapshot_json(snapshot: &SettingsSnapshot) -> Value {
    serde_json::to_value(snapshot).expect("serializable")
}

pub fn assert_round_trips<T>(json: &str)
where
    T: serde::Serialize + serde::de::DeserializeOwned,
{
    let original: Value = serde_json::from_str(json).expect("json");
    let parsed: T = serde_json::from_value(original.clone()).expect("parse");
    assert_eq!(serde_json::to_value(&parsed).expect("serialize"), original);
}

pub fn internal_message(error: CoreError) -> String {
    match error {
        CoreError::InternalAppError { message } => message,
        other => panic!("expected internal_app_error category, got {other:?}"),
    }
}

pub fn read_only_message(error: CoreError) -> String {
    match error {
        CoreError::SettingsReadOnly { message } => message,
        other => panic!("expected settings_read_only variant, got {other:?}"),
    }
}

pub fn assert_read_only_block(error: CoreError, app_text: &str, detail: &str) -> String {
    let message = read_only_message(error);
    assert_eq!(message, format!("{app_text} {detail}"));
    message
}
