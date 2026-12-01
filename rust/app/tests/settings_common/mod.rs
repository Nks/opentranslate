#![allow(dead_code)]

use opentranslate_core::error::{CoreError, ErrorParts};
use opentranslate_core::settings::{Clock, PathDataDir, SettingsStore};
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
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path().to_path_buf();
        let store = SettingsStore::new(Box::new(PathDataDir::new(&root)), Box::new(FixedClock));
        Self {
            _dir: dir,
            root,
            store,
        }
    }

    pub fn file_path(&self) -> std::path::PathBuf {
        self.root.join("settings.json")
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

    pub fn exists(&self) -> bool {
        self.file_path().exists()
    }

    pub fn quarantined(&self) -> bool {
        self.root.join(QUARANTINED_NAME).exists()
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

    pub fn update(&self, patch: Value) -> Result<SettingsSnapshot, CoreError> {
        let parsed: SettingsPatch = serde_json::from_value(patch).expect("patch");
        self.store.settings_update(&parsed)
    }
}

pub fn default_file() -> Value {
    serde_json::from_str(DEFAULT_BYTES).expect("default")
}

pub fn snapshot_json(snapshot: &SettingsSnapshot) -> Value {
    serde_json::to_value(snapshot).expect("serializable")
}

pub fn unknown_parts(error: CoreError) -> ErrorParts {
    match error {
        CoreError::Unknown(parts) => parts,
        other => panic!("expected unknown category, got {other:?}"),
    }
}
