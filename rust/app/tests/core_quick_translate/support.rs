#![allow(dead_code)]

use std::collections::VecDeque;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::Mutex;
use std::time::Duration;

use opentranslate_core::core::{Core, CoreDeps};
use opentranslate_core::deps::{Clipboard, CoreEvents, PathDataDir, Sleeper};
use opentranslate_core::secrets::SecretsVault;
use opentranslate_core::settings::SettingsPlatform;
use opentranslate_core::{KeyEvent, QuickTranslateEvents};

use crate::core_support::{FixedClock, START_MS, SeqIds, TempDir};

pub struct InstantSleeper {
    slept: Mutex<Vec<Duration>>,
}

impl InstantSleeper {
    pub fn new() -> Self {
        Self {
            slept: Mutex::new(Vec::new()),
        }
    }

    pub fn slept(&self) -> Vec<Duration> {
        self.slept.lock().unwrap().clone()
    }
}

impl Sleeper for InstantSleeper {
    fn sleep(&self, duration: Duration) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        self.slept.lock().unwrap().push(duration);
        Box::pin(std::future::ready(()))
    }
}

pub struct GateSleeper {
    gate: tokio::sync::Mutex<()>,
}

impl GateSleeper {
    pub fn new() -> Self {
        Self {
            gate: tokio::sync::Mutex::new(()),
        }
    }

    pub async fn hold(&self) -> tokio::sync::MutexGuard<'_, ()> {
        self.gate.lock().await
    }
}

impl Sleeper for GateSleeper {
    fn sleep(&self, _duration: Duration) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        let gate = &self.gate;
        Box::pin(async move {
            let _entered = gate.lock().await;
        })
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
        *self.reads.lock().unwrap()
    }
}

impl Clipboard for ScriptedClipboard {
    fn read_text(&self) -> String {
        *self.reads.lock().unwrap() += 1;
        self.queue.lock().unwrap().pop_front().unwrap_or_default()
    }
}

#[derive(Default)]
pub struct RecordingEvents {
    texts: Mutex<Vec<String>>,
}

impl RecordingEvents {
    pub fn texts(&self) -> Vec<String> {
        self.texts.lock().unwrap().clone()
    }
}

impl CoreEvents for RecordingEvents {
    fn apply_shortcuts(&self, _accelerator: String, _enabled: bool) {}

    fn apply_tray(&self, _show_tray: bool) {}

    fn apply_close_behavior(&self, _behavior: String) {}
}

impl QuickTranslateEvents for RecordingEvents {
    fn on_quick_translate_text(&self, text: String) {
        self.texts.lock().unwrap().push(text);
    }
}

pub struct QtHarness {
    pub dir: TempDir,
    pub core: Core,
    pub clock: Arc<FixedClock>,
    pub events: Arc<RecordingEvents>,
    pub clipboard: Arc<ScriptedClipboard>,
    pub sleeper: Arc<InstantSleeper>,
}

pub fn qt_harness(clipboard_texts: &[&str]) -> QtHarness {
    build_harness(clipboard_texts, true)
}

pub fn qt_harness_without_clipboard() -> QtHarness {
    build_harness(&["Unread"], false)
}

fn build_harness(clipboard_texts: &[&str], register_clipboard: bool) -> QtHarness {
    let dir = TempDir::new();
    let clock = Arc::new(FixedClock::new(START_MS));
    let events = Arc::new(RecordingEvents::default());
    let sleeper = Arc::new(InstantSleeper::new());
    let clipboard = Arc::new(ScriptedClipboard::new(clipboard_texts));
    let core = Core::new(CoreDeps {
        clock: clock.clone(),
        ids: Arc::new(SeqIds::default()),
        data_dir: Arc::new(PathDataDir::new(dir.path())),
        vault: SecretsVault::in_memory(dir.path(), clock.clone(), None),
        platform: SettingsPlatform::Linux,
        events: events.clone(),
        sleeper: sleeper.clone(),
    })
    .unwrap();
    if register_clipboard {
        core.set_clipboard(Arc::clone(&clipboard) as Arc<dyn Clipboard>);
    }
    core.set_quick_translate_events(Arc::clone(&events) as Arc<dyn QuickTranslateEvents>);
    QtHarness {
        dir,
        core,
        clock,
        events,
        clipboard,
        sleeper,
    }
}

pub async fn keydown(harness: &QtHarness, event: KeyEvent) {
    if harness.core.chord_key_down(&event) {
        harness.core.chord_clipboard_read().await;
    }
}

pub fn reopen_core(harness: &QtHarness) -> Core {
    let clock = Arc::new(FixedClock::new(START_MS));
    Core::new(CoreDeps {
        clock: clock.clone(),
        ids: Arc::new(SeqIds::default()),
        data_dir: Arc::new(PathDataDir::new(harness.dir.path())),
        vault: SecretsVault::in_memory(harness.dir.path(), clock, None),
        platform: SettingsPlatform::Linux,
        events: Arc::new(RecordingEvents::default()),
        sleeper: Arc::new(InstantSleeper::new()),
    })
    .expect("core rebuilt over the same data dir")
}

pub fn ctrl_press(key: &str) -> KeyEvent {
    KeyEvent {
        key: key.to_owned(),
        meta: false,
        ctrl: true,
        alt: false,
        shift: false,
    }
}

pub fn press_at(clock: &FixedClock, key: &str, at_ms: i64) -> KeyEvent {
    clock.set(at_ms);
    ctrl_press(key)
}

pub fn press_meta_at(clock: &FixedClock, key: &str, at_ms: i64) -> KeyEvent {
    clock.set(at_ms);
    KeyEvent {
        key: key.to_owned(),
        meta: true,
        ctrl: false,
        alt: false,
        shift: false,
    }
}
