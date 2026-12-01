#![allow(dead_code)]

use std::env;
use std::fs;
use std::path::Path;
use std::path::PathBuf;
use std::process;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::PoisonError;
use std::sync::atomic::AtomicU32;
use std::sync::atomic::Ordering;

use opentranslate_core::CoreEvents;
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
