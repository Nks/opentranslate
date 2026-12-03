#![allow(dead_code)]

use std::path::Path;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicI64, AtomicU64, AtomicUsize, Ordering};

use opentranslate_core::error::{CoreError, ErrorParts};
use opentranslate_core::history::iso_utc;
use opentranslate_core::types::history::{HistoryAddRequest, HistoryEntry, HistoryListRequest};
use opentranslate_core::types::settings::{SettingsPatch, SettingsSnapshot};
use opentranslate_core::{Clock, HistoryService, IdSource, SettingsStore};
use serde_json::Value;

pub const START_MS: i64 = 1_700_000_000_000;
pub const START_ISO: &str = "2023-11-14T22:13:20.000Z";
pub const HOUR_MS: i64 = 3_600_000;
const DAY_MS: i64 = 86_400_000;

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

pub struct ConstIds(pub &'static str);

impl IdSource for ConstIds {
    fn uuid_v4(&self) -> String {
        self.0.to_owned()
    }
}

pub struct FakeSettings {
    pub snapshot: Mutex<SettingsSnapshot>,
    pub patches: Mutex<Vec<Value>>,
    pub loads: AtomicUsize,
}

impl FakeSettings {
    pub fn new(enabled: bool, mode: &str) -> Self {
        Self {
            snapshot: Mutex::new(snapshot(enabled, mode)),
            patches: Mutex::new(Vec::new()),
            loads: AtomicUsize::new(0),
        }
    }
}

impl SettingsStore for FakeSettings {
    fn load(&self) -> Result<SettingsSnapshot, CoreError> {
        self.loads.fetch_add(1, Ordering::SeqCst);
        Ok(self.snapshot.lock().unwrap().clone())
    }

    fn save(&self, patch: &SettingsPatch) -> Result<(), CoreError> {
        self.patches
            .lock()
            .unwrap()
            .push(patch.app.clone().unwrap_or(Value::Null));
        let enabled = patch
            .app
            .as_ref()
            .and_then(Value::as_object)
            .and_then(|app| app.get("historyEnabled"));
        match enabled {
            Some(Value::Bool(flag)) => {
                self.snapshot.lock().unwrap().app.history_enabled = *flag;
                Ok(())
            }
            _ => Err(CoreError::Unknown(ErrorParts::with_detail(
                "Error",
                "Invalid settings update at app.historyEnabled: must be true or false",
                "Invalid settings update at app.historyEnabled: ",
                "must be true or false",
            ))),
        }
    }
}

pub struct Harness {
    pub dir: tempfile::TempDir,
    pub service: HistoryService,
    pub clock: Arc<FixedClock>,
    pub settings: Arc<FakeSettings>,
}

pub fn harness(enabled: bool, mode: &str) -> Harness {
    harness_with_ids(enabled, mode, Arc::new(SeqIds::default()))
}

pub fn harness_with_ids(enabled: bool, mode: &str, ids: Arc<dyn IdSource>) -> Harness {
    let dir = tempfile::tempdir().expect("tempdir for the history harness");
    let settings = Arc::new(FakeSettings::new(enabled, mode));
    let clock = Arc::new(FixedClock::new(START_MS));
    let service = HistoryService::new(dir.path(), settings.clone(), clock.clone(), ids);
    Harness {
        dir,
        service,
        clock,
        settings,
    }
}

pub fn snapshot(enabled: bool, mode: &str) -> SettingsSnapshot {
    let text = r#"{"app":{"launchAtStartup":false,"theme":"system","defaultTargetLanguage":null,"debounceMs":350,"historyEnabled":@ENABLE,"historyRetentionMode":"@MODE","showTray":true,"closeBehavior":"ask","shortcuts":{"quickTranslate":"CommandOrControl+C+C","openMain":"CommandOrControl+Shift+T","quickTranslateEnabled":true},"advanced":{"requestTimeoutMs":15000},"activeProvider":{"providerId":null,"sourceSelection":{"mode":"auto"},"targetLanguage":null},"targetHistory":[]},"providers":{}}"#;
    serde_json::from_str(
        &text
            .replace("@ENABLE", &enabled.to_string())
            .replace("@MODE", mode),
    )
    .unwrap()
}

pub fn base_add() -> HistoryAddRequest {
    HistoryAddRequest {
        source_text: "Hello".to_owned(),
        translated_text: "Hola".to_owned(),
        source_language_code: "en".to_owned(),
        target_language_code: "es".to_owned(),
        provider: "libretranslate".to_owned(),
    }
}

pub fn add_text(source_text: &str, created_offset_ms: i64, harness: &Harness) -> HistoryEntry {
    harness.clock.set(START_MS + created_offset_ms);
    let input = HistoryAddRequest {
        source_text: source_text.to_owned(),
        translated_text: format!("{source_text} translated"),
        source_language_code: "en".to_owned(),
        target_language_code: "es".to_owned(),
        provider: "libretranslate".to_owned(),
    };
    harness
        .service
        .history_add(&input)
        .expect("seed add succeeds")
        .expect("seed add stores while enabled")
}

pub fn days_ago(days: i64) -> i64 {
    -(days * DAY_MS)
}

pub fn open_raw(path: &Path) -> rusqlite::Connection {
    rusqlite::Connection::open(path).expect("raw sqlite open")
}

pub fn ids_of(entries: &[HistoryEntry]) -> Vec<String> {
    entries.iter().map(|entry| entry.id.clone()).collect()
}

pub fn list_ids(h: &Harness) -> Vec<String> {
    let rows = h
        .service
        .history_list(&HistoryListRequest::default())
        .expect("list answers");
    ids_of(&rows)
}

pub fn name_of(error: &CoreError) -> (&str, &str) {
    (error.category_id(), error.error_name())
}
