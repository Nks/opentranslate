//! The quick-translate lines of CONTRACT section 9: `platform` fixes the
//! case's platform as the first line and the core boots with it; `shortcut`,
//! `clipboard`, `key`, `tray_quick_translate` and `settle` drive the core's
//! `set_shortcut`, `chord_key_down` with its spawned `chord_clipboard_read`,
//! and `quick_translate_now` through a harness `Clipboard` and a harness
//! `QuickTranslateEvents` that records the event lines; `settle` awaits every
//! tracked read and answers the settled line after the event lines delivered
//! before it. A `shortcut` line whose `platform` differs from the case
//! platform answers an error line: one case covers one platform, as an
//! installed app has one platform.

use std::mem;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use opentranslate_core::Clipboard;
use opentranslate_core::Core;
use opentranslate_core::KeyEvent;
use opentranslate_core::QuickTranslateEvents;
use opentranslate_core::settings::SettingsPlatform;
use serde_json::Value;
use tokio::task::JoinHandle;

use crate::effects::SharedEffects;
use crate::lines::{
    INVALID_LINE_MESSAGE, NOT_WIRED_MESSAGE, error_line, field, join_lines, library_failure,
    plain_error, read_boolean, read_string, settled_line,
};
use crate::session::Session;

const EVENT_NAME: &str = "quick_translate_text";
const CASE_PLATFORM_DARWIN: &str = "darwin";
const CASE_PLATFORM_LINUX: &str = "linux";

#[derive(Default)]
struct ClipboardState {
    text: String,
    fail: bool,
}

#[derive(Default)]
struct HarnessClipboard {
    state: Mutex<ClipboardState>,
}

impl HarnessClipboard {
    fn lock(&self) -> MutexGuard<'_, ClipboardState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn set_text(&self, text: &str) {
        let mut state = self.lock();
        text.clone_into(&mut state.text);
        state.fail = false;
    }

    fn set_fail(&self) {
        self.lock().fail = true;
    }
}

impl Clipboard for HarnessClipboard {
    fn read_text(&self) -> String {
        let mut state = self.lock();
        if state.fail {
            state.fail = false;
            return String::new();
        }
        state.text.clone()
    }
}

struct QtEventSink {
    effects: SharedEffects,
    count: AtomicU64,
}

impl QtEventSink {
    fn count(&self) -> u64 {
        self.count.load(Ordering::Relaxed)
    }
}

impl QuickTranslateEvents for QtEventSink {
    fn on_quick_translate_text(&self, text: String) {
        self.count.fetch_add(1, Ordering::Relaxed);
        self.effects.record_event(EVENT_NAME, &text);
    }
}

pub(crate) struct QtRuntime {
    clipboard: Arc<HarnessClipboard>,
    events: Arc<QtEventSink>,
    reads: Vec<JoinHandle<()>>,
}

impl QtRuntime {
    pub(crate) fn new(effects: &SharedEffects) -> Self {
        Self {
            clipboard: Arc::new(HarnessClipboard::default()),
            events: Arc::new(QtEventSink {
                effects: effects.clone(),
                count: AtomicU64::new(0),
            }),
            reads: Vec::new(),
        }
    }

    pub(crate) fn install(&self, core: &Core) {
        let clipboard = Arc::clone(&self.clipboard);
        let events = Arc::clone(&self.events);
        core.set_clipboard(clipboard);
        core.set_quick_translate_events(events);
    }
}

impl Session {
    pub(crate) fn handle_platform_line(
        &mut self,
        request: &Value,
        id: Option<&Value>,
    ) -> Option<String> {
        let Some(platform_name) = read_string(field(request, "platform")) else {
            return Some(plain_error(id, INVALID_LINE_MESSAGE));
        };
        let platform = match platform_name {
            CASE_PLATFORM_DARWIN => SettingsPlatform::Darwin,
            CASE_PLATFORM_LINUX => SettingsPlatform::Linux,
            _ => return Some(plain_error(id, INVALID_LINE_MESSAGE)),
        };
        if self.lines_seen != 1 {
            return Some(plain_error(id, INVALID_LINE_MESSAGE));
        }
        self.case_platform = platform;
        None
    }

    pub(crate) async fn handle_quick_translate(
        &mut self,
        request: &Value,
        id: Option<&Value>,
        type_name: &str,
    ) -> Option<String> {
        match type_name {
            "shortcut" => self.handle_quick_translate_shortcut(request, id),
            "clipboard" => self.handle_quick_translate_clipboard(request, id),
            "key" => self.handle_quick_translate_key(request, id),
            "tray_quick_translate" => self.handle_tray_quick_translate(id),
            _ => Some(self.handle_settle().await),
        }
    }

    fn qt_core(&mut self, id: Option<&Value>) -> Result<Arc<Core>, String> {
        if let Err(error) = self.boot() {
            return Err(error_line(id, &error));
        }
        match self.core.clone() {
            Some(core) => Ok(core),
            None => Err(error_line(id, &library_failure("Error", NOT_WIRED_MESSAGE))),
        }
    }

    fn handle_quick_translate_shortcut(
        &mut self,
        request: &Value,
        id: Option<&Value>,
    ) -> Option<String> {
        let (Some(accelerator), Some(enabled)) = (
            read_string(field(request, "accelerator")),
            read_boolean(field(request, "enabled")),
        ) else {
            return Some(plain_error(id, INVALID_LINE_MESSAGE));
        };
        if let Some(platform) = field(request, "platform")
            && read_string(Some(platform)) != Some(self.case_platform.as_str())
        {
            return Some(plain_error(id, INVALID_LINE_MESSAGE));
        }
        let core = match self.qt_core(id) {
            Ok(core) => core,
            Err(line) => return Some(line),
        };
        match core.set_shortcut(accelerator.to_owned(), enabled) {
            Ok(()) => None,
            Err(reason) => Some(plain_error(id, &reason)),
        }
    }

    fn handle_quick_translate_clipboard(
        &mut self,
        request: &Value,
        id: Option<&Value>,
    ) -> Option<String> {
        if let Some(text_raw) = field(request, "text") {
            let Some(text) = read_string(Some(text_raw)) else {
                return Some(plain_error(id, INVALID_LINE_MESSAGE));
            };
            if field(request, "fail").is_some() {
                return Some(plain_error(id, INVALID_LINE_MESSAGE));
            }
            self.qt.clipboard.set_text(text);
            return None;
        }
        if read_boolean(field(request, "fail")) == Some(true) {
            self.qt.clipboard.set_fail();
            return None;
        }
        Some(plain_error(id, INVALID_LINE_MESSAGE))
    }

    fn handle_quick_translate_key(
        &mut self,
        request: &Value,
        id: Option<&Value>,
    ) -> Option<String> {
        let (Some(key), Some(meta), Some(ctrl), Some(alt), Some(shift)) = (
            read_string(field(request, "key")),
            optional_flag(request, "meta"),
            optional_flag(request, "ctrl"),
            optional_flag(request, "alt"),
            optional_flag(request, "shift"),
        ) else {
            return Some(plain_error(id, INVALID_LINE_MESSAGE));
        };
        let core = match self.qt_core(id) {
            Ok(core) => core,
            Err(line) => return Some(line),
        };
        if core.chord_key_down(&KeyEvent {
            key: key.to_owned(),
            meta,
            ctrl,
            alt,
            shift,
        }) {
            let read = self
                .handle
                .spawn(async move { core.chord_clipboard_read().await });
            self.qt.reads.push(read);
        }
        None
    }

    fn handle_tray_quick_translate(&mut self, id: Option<&Value>) -> Option<String> {
        let core = match self.qt_core(id) {
            Ok(core) => core,
            Err(line) => return Some(line),
        };
        core.quick_translate_now();
        None
    }

    async fn handle_settle(&mut self) -> String {
        for read in mem::take(&mut self.qt.reads) {
            let _joined = read.await;
        }
        let mut lines = self.effects.take_loose_lines();
        lines.push(settled_line(self.qt.events.count()));
        join_lines(&lines)
    }
}

fn optional_flag(request: &Value, name: &str) -> Option<bool> {
    match field(request, name) {
        None => Some(false),
        Some(value) => read_boolean(Some(value)),
    }
}
