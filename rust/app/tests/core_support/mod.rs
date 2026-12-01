#![allow(dead_code)]

pub mod fake_provider;
pub mod provider;

pub use provider::*;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use opentranslate_core::core::{Core, CoreDeps};
use opentranslate_core::deps::{Clock, CoreEvents, IdSource, PathDataDir};
use opentranslate_core::error::CoreError;
use opentranslate_core::history::iso_utc;
use opentranslate_core::secrets::SecretsVault;
use opentranslate_core::settings::SettingsPlatform;
use opentranslate_core::types::history::{
    HistoryAddRequest, HistoryDeleteRequest, HistoryEntry, HistorySearchRequest,
    HistoryToggleRequest,
};
use opentranslate_core::types::secrets::{
    SecretsSetRequest, SecretsSetResponse, SecretsTestRequest, SecretsTestResponse,
};
use opentranslate_core::types::settings::{
    CredentialProfile, PickFileResponse, SettingsPatch, SettingsSnapshot,
};
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};

pub const START_MS: i64 = 1_700_000_000_000;
pub const START_ISO: &str = "2023-11-14T22:13:20.000Z";
pub const HOUR_MS: i64 = 3_600_000;

static COUNTER: AtomicU64 = AtomicU64::new(0);

pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "translator-rn-corefacade-core-it-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn write_settings(&self, value: &Value) {
        std::fs::write(self.0.join("settings.json"), value.to_string()).unwrap();
    }

    pub fn write_settings_text(&self, text: &str) {
        std::fs::write(self.0.join("settings.json"), text).unwrap();
    }

    pub fn settings_text(&self) -> String {
        fs::read_to_string(self.0.join("settings.json")).unwrap()
    }

    pub fn has_file(&self, name: &str) -> bool {
        self.0.join(name).exists()
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub struct FixedClock(AtomicI64);

impl FixedClock {
    pub fn new(ms: i64) -> Self {
        Self(AtomicI64::new(ms))
    }

    pub fn set(&self, ms: i64) {
        self.0.store(ms, Ordering::SeqCst);
    }
}

impl Clock for FixedClock {
    fn now_ms(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }

    fn now_iso(&self) -> String {
        iso_utc(self.0.load(Ordering::SeqCst))
    }
}

pub struct SeqIds(AtomicU64);

impl Default for SeqIds {
    fn default() -> Self {
        Self(AtomicU64::new(1))
    }
}

impl IdSource for SeqIds {
    fn uuid_v4(&self) -> String {
        let step = self.0.fetch_add(1, Ordering::SeqCst);
        format!("{step:08}-0000-4000-8000-000000000000")
    }
}

#[derive(Default)]
pub struct Recorded(Mutex<Vec<String>>);

impl Recorded {
    pub fn events(&self) -> Vec<String> {
        self.0.lock().unwrap().clone()
    }
}

impl CoreEvents for Recorded {
    fn apply_shortcuts(&self, accelerator: String, enabled: bool) {
        self.0
            .lock()
            .unwrap()
            .push(format!("shortcuts:{accelerator}|{enabled}"));
    }

    fn apply_tray(&self, show_tray: bool) {
        self.0.lock().unwrap().push(format!("tray:{show_tray}"));
    }

    fn apply_close_behavior(&self, behavior: String) {
        self.0.lock().unwrap().push(format!("close:{behavior}"));
    }
}

pub struct CoreHarness {
    pub dir: TempDir,
    pub core: Core,
    pub clock: Arc<FixedClock>,
    pub events: Arc<Recorded>,
    pub vault_reads: Arc<Mutex<Vec<String>>>,
}

pub fn core_harness() -> CoreHarness {
    let dir = TempDir::new();
    let clock = Arc::new(FixedClock::new(START_MS));
    let events = Arc::new(Recorded::default());
    let vault_reads = Arc::new(Mutex::new(Vec::new()));
    let reads = vault_reads.clone();
    let vault = SecretsVault::in_memory(
        dir.path(),
        clock.clone(),
        Some(Arc::new(move |provider_id| {
            reads.lock().unwrap().push(provider_id.to_owned());
        })),
    );
    let core = Core::new(CoreDeps {
        clock: clock.clone(),
        ids: Arc::new(SeqIds::default()),
        data_dir: Arc::new(PathDataDir::new(dir.path())),
        vault,
        platform: SettingsPlatform::Linux,
        events: events.clone(),
        sleeper: Arc::new(NoopSleeper),
        api_base_url_override: None,
        token_url_override: None,
    })
    .unwrap();
    CoreHarness {
        dir,
        core,
        clock,
        events,
        vault_reads,
    }
}

pub fn request<T: DeserializeOwned>(value: Value) -> T {
    serde_json::from_value(value).unwrap()
}

pub fn patch(app: Value) -> SettingsPatch {
    let mut payload = Map::new();
    payload.insert("app".to_owned(), app);
    request(Value::Object(payload))
}

pub fn snapshot_json(snapshot: &SettingsSnapshot) -> Value {
    serde_json::to_value(snapshot).unwrap()
}

pub fn base_add() -> Value {
    json!({
        "sourceText": "Hello",
        "translatedText": "Hola",
        "sourceLanguageCode": "en",
        "targetLanguageCode": "es",
        "provider": "libretranslate",
    })
}

pub fn pick(
    core: &Core,
    file_path: Option<String>,
    profile: Option<CredentialProfile>,
) -> PickFileResponse {
    core.pick_credentials_file(file_path, profile)
        .expect("in-band")
}

pub fn add(core: &Core, payload: Value) -> Option<HistoryEntry> {
    let input: HistoryAddRequest = request(payload);
    core.history_add(&input).unwrap()
}

pub fn add_default(core: &Core) -> Option<HistoryEntry> {
    add(core, base_add())
}

pub fn listed_ids(core: &Core) -> Vec<String> {
    let rows = core.history_list(&request(json!({}))).unwrap();
    rows.into_iter().map(|entry| entry.id).collect()
}

pub fn search_count(core: &Core, query: &str) -> usize {
    let input: HistorySearchRequest = request(json!({ "query": query }));
    core.history_search(&input).unwrap().len()
}

pub fn toggle(core: &Core, enabled: Value) -> Result<(), CoreError> {
    let mut payload = Map::new();
    payload.insert("enabled".to_owned(), enabled);
    let input: HistoryToggleRequest = request(Value::Object(payload));
    core.history_toggle(&input)
}

pub fn remove(core: &Core, id: Value) {
    let mut payload = Map::new();
    payload.insert("id".to_owned(), id);
    let input: HistoryDeleteRequest = request(Value::Object(payload));
    core.history_delete(&input).unwrap();
}

pub fn store_secret(core: &Core, provider_id: &str, secret: &str) -> SecretsSetResponse {
    let input: SecretsSetRequest = request(json!({ "providerId": provider_id, "secret": secret }));
    core.secrets_set(&input).unwrap()
}

pub fn lookup_secret(core: &Core, provider_id: &str) -> SecretsTestResponse {
    let input: SecretsTestRequest = request(json!({ "providerId": provider_id }));
    core.secrets_test(&input).unwrap()
}

pub fn default_file_value() -> Value {
    json!({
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
            "advanced": { "requestTimeoutMs": 15000 },
            "activeProvider": {
                "providerId": null,
                "sourceSelection": { "mode": "auto" },
                "targetLanguage": null
            },
            "targetHistory": []
        },
        "providers": {}
    })
}

pub fn quarantine_stamp(ms: i64) -> String {
    iso_utc(ms).replace(&[':', '.'][..], "-")
}
