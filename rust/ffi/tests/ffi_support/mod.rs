#![allow(dead_code)]

use std::collections::VecDeque;
use std::env;
use std::fs;
use std::path::Path;
use std::path::PathBuf;
use std::process;
use std::sync::Arc;
use std::sync::Condvar;
use std::sync::Mutex;
use std::sync::PoisonError;
use std::sync::atomic::AtomicU32;
use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::time::Duration;
use std::time::Instant;

use opentranslate_core::Clipboard;
use opentranslate_core::CoreEvents;
use opentranslate_core::QuickTranslateEvents;
use opentranslate_core::types::providers::ProviderValue;
use opentranslate_core::types::settings::{
    AppSettingsPatch, CloseBehavior, ProviderSettingsPatch, SettingsPatch,
};
use opentranslate_core::types::translation::SourceLanguageSelection;
use opentranslate_ffi::CoreObject;
use opentranslate_ffi::records::FfiTranslationInput;

static TEMP_COUNTER: AtomicU32 = AtomicU32::new(0);

pub struct TempDir {
    path: PathBuf,
}

impl TempDir {
    pub fn new(label: &str) -> Self {
        let unique = TEMP_COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = env::temp_dir().join(format!(
            "translator-rn-ffi-{label}-{}-{unique}",
            process::id()
        ));
        fs::create_dir_all(&path).expect("temp data dir created");
        let path = fs::canonicalize(&path).expect("canonical temp data dir");
        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn path_text(&self) -> String {
        self.path.to_string_lossy().into_owned()
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[derive(Default)]
pub struct EventRecorder {
    events: Mutex<Vec<String>>,
}

impl EventRecorder {
    fn push(&self, event: String) {
        self.events
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(event);
    }

    pub fn events(&self) -> Vec<String> {
        self.events
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl CoreEvents for EventRecorder {
    fn apply_shortcuts(&self, accelerator: String, enabled: bool) {
        self.push(format!("shortcuts {accelerator} {enabled}"));
    }

    fn apply_tray(&self, show_tray: bool) {
        self.push(format!("tray {show_tray}"));
    }

    fn apply_close_behavior(&self, behavior: String) {
        self.push(format!("close {behavior}"));
    }
}

pub struct ScriptedClipboard {
    queue: Mutex<VecDeque<String>>,
    reads: Mutex<usize>,
}

impl ScriptedClipboard {
    pub fn new(texts: &[&str]) -> Self {
        Self {
            queue: Mutex::new(texts.iter().map(|text| (*text).to_owned()).collect()),
            reads: Mutex::new(0),
        }
    }

    pub fn reads(&self) -> usize {
        *self.reads.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Clipboard for ScriptedClipboard {
    fn read_text(&self) -> String {
        *self.reads.lock().unwrap_or_else(PoisonError::into_inner) += 1;
        self.queue
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pop_front()
            .unwrap_or_default()
    }
}

const READ_HOLD_LIMIT: Duration = Duration::from_secs(10);

pub struct GatedClipboard {
    text: String,
    gate: Mutex<ClipboardGate>,
    condvar: Condvar,
}

#[derive(Default)]
struct ClipboardGate {
    reads: usize,
    started: bool,
    released: bool,
}

impl GatedClipboard {
    pub fn armed(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            gate: Mutex::new(ClipboardGate::default()),
            condvar: Condvar::new(),
        }
    }

    pub fn reads(&self) -> usize {
        self.gate
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .reads
    }

    pub fn wait_for_read_to_start(&self, limit: Duration) -> bool {
        let deadline = Instant::now() + limit;
        let mut held = self.gate.lock().unwrap_or_else(PoisonError::into_inner);
        while !held.started {
            let Some(remaining) = deadline.checked_duration_since(Instant::now()) else {
                return false;
            };
            let (next, _outcome) = self
                .condvar
                .wait_timeout(held, remaining)
                .unwrap_or_else(PoisonError::into_inner);
            held = next;
        }
        true
    }

    pub fn release_reads(&self) {
        let mut gate = self.gate.lock().unwrap_or_else(PoisonError::into_inner);
        gate.released = true;
        self.condvar.notify_all();
    }
}

impl Clipboard for GatedClipboard {
    fn read_text(&self) -> String {
        let mut state = self.gate.lock().unwrap_or_else(PoisonError::into_inner);
        state.reads += 1;
        state.started = true;
        self.condvar.notify_all();
        let (_held, _timed_out) = self
            .condvar
            .wait_timeout_while(state, READ_HOLD_LIMIT, |gate| !gate.released)
            .unwrap_or_else(PoisonError::into_inner);
        self.text.clone()
    }
}

pub struct TranslateTextSink {
    sender: Mutex<mpsc::Sender<String>>,
}

impl TranslateTextSink {
    pub fn pair() -> (mpsc::Receiver<String>, Arc<Self>) {
        let (sender, receiver) = mpsc::channel();
        (
            receiver,
            Arc::new(Self {
                sender: Mutex::new(sender),
            }),
        )
    }
}

impl QuickTranslateEvents for TranslateTextSink {
    fn on_quick_translate_text(&self, text: String) {
        let sender = self.sender.lock().unwrap_or_else(PoisonError::into_inner);
        let _ = sender.send(text);
    }
}

pub fn open_core(label: &str, recorder: Arc<EventRecorder>) -> (TempDir, Arc<CoreObject>) {
    let temp = TempDir::new(label);
    let core =
        CoreObject::new_with_test_vault(temp.path_text(), recorder).expect("core constructed");
    (temp, core)
}

pub fn translation_input() -> FfiTranslationInput {
    FfiTranslationInput {
        text: "Hello".to_owned(),
        source: SourceLanguageSelection::Auto,
        target_language: "es".to_owned(),
        format: None,
        timeout_ms: None,
    }
}

pub fn debounce_patch(ms: u32) -> SettingsPatch {
    SettingsPatch {
        app: Some(AppSettingsPatch {
            debounce_ms: Some(ms),
            ..AppSettingsPatch::default()
        }),
        ..SettingsPatch::default()
    }
}

pub fn close_behavior_patch(behavior: CloseBehavior) -> SettingsPatch {
    SettingsPatch {
        app: Some(AppSettingsPatch {
            close_behavior: Some(behavior),
            ..AppSettingsPatch::default()
        }),
        ..SettingsPatch::default()
    }
}

pub fn libre_endpoint_patch(endpoint: &str) -> SettingsPatch {
    SettingsPatch {
        providers: std::collections::HashMap::from([(
            "libretranslate".to_owned(),
            ProviderSettingsPatch {
                values: std::collections::HashMap::from([(
                    "endpoint".to_owned(),
                    ProviderValue::text(endpoint),
                )]),
            },
        )]),
        ..SettingsPatch::default()
    }
}
