use std::sync::Arc;
use std::sync::MutexGuard;
use std::sync::PoisonError;
use std::time::Duration;

use crate::core::Core;
use crate::core::blocking::run_on_blocking;
use crate::deps::Clipboard;
use crate::deps::QuickTranslateEvents;
use crate::ported::js::js_trim;
use crate::quick_translate::CLIPBOARD_READ_DELAY_MS;
use crate::quick_translate::chord::ChordDetector;
use crate::quick_translate::chord::KeyEvent;
use crate::quick_translate::registrar::check_accelerator;

#[derive(Default)]
pub(crate) struct ShortcutState {
    accelerator: Option<String>,
    enabled: bool,
    detector: Option<ChordDetector>,
}

impl Core {
    pub fn set_clipboard(&self, clipboard: Arc<dyn Clipboard>) {
        *self.lock_clipboard() = Some(clipboard);
    }

    pub fn set_quick_translate_events(&self, events: Arc<dyn QuickTranslateEvents>) {
        *self.lock_quick_translate_events() = Some(events);
    }

    pub fn set_shortcut(&self, accelerator: String, enabled: bool) -> Result<(), String> {
        let mut state = self.lock_shortcut_state();
        if state.accelerator.as_deref() == Some(accelerator.as_str()) && state.enabled == enabled {
            return Ok(());
        }
        if !enabled {
            state.accelerator = Some(accelerator);
            state.enabled = false;
            state.detector = None;
            return Ok(());
        }
        let shortcut = check_accelerator(&accelerator, self.platform.as_str())?;
        state.accelerator = Some(accelerator);
        state.enabled = true;
        state.detector = Some(ChordDetector::new(&shortcut));
        Ok(())
    }

    #[must_use]
    pub fn chord_key_down(&self, event: &KeyEvent) -> bool {
        let now_ms = self.clock.now_ms();
        self.lock_shortcut_state()
            .detector
            .as_mut()
            .is_some_and(|detector| detector.on_key_down(event, now_ms))
    }

    pub async fn chord_clipboard_read(&self) {
        self.sleeper
            .sleep(Duration::from_millis(CLIPBOARD_READ_DELAY_MS))
            .await;
        let Some(clipboard) = self.lock_clipboard().clone() else {
            return;
        };
        let Ok(text) = run_on_blocking(move || clipboard.read_text()).await else {
            return;
        };
        self.deliver_quick_translate_text(&text);
    }

    pub fn quick_translate_now(&self) {
        let Some(clipboard) = self.lock_clipboard().clone() else {
            return;
        };
        let text = clipboard.read_text();
        self.deliver_quick_translate_text(&text);
    }

    fn deliver_quick_translate_text(&self, text: &str) {
        let trimmed = js_trim(text);
        if trimmed.is_empty() {
            return;
        }
        let Some(events) = self.lock_quick_translate_events().clone() else {
            return;
        };
        events.on_quick_translate_text(trimmed.to_owned());
    }

    fn lock_shortcut_state(&self) -> MutexGuard<'_, ShortcutState> {
        self.shortcut_state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn lock_clipboard(&self) -> MutexGuard<'_, Option<Arc<dyn Clipboard>>> {
        self.clipboard
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn lock_quick_translate_events(&self) -> MutexGuard<'_, Option<Arc<dyn QuickTranslateEvents>>> {
        self.quick_translate_events
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}
