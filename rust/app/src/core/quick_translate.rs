//! Quick-translate orchestration on the `Core` (CONTRACT section 7,
//! `rust/research/main-process.md` sections 1 to 3): the registered
//! accelerator's chord detector fed by UI-forwarded keydowns stamped on the
//! injected clock at delivery, the delayed clipboard read through the
//! injected `Sleeper` with the foreign read on the blocking pool, the trim
//! and empty-skip of `quick-translate-controller.ts`, and the
//! tray-triggered immediate read. The OS key hook, the Accessibility gate
//! and the failure dialogs stay in the apps.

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

/// The shortcut half of the quick-translate state: the accelerator the
/// detector matches, whether keys are honored, and the remembered
/// accelerator of the last accepted or disabled registration
/// (`quick-translate-controller.ts` `lastApplied`/`lastEnabled`).
#[derive(Default)]
pub(crate) struct ShortcutState {
    accelerator: Option<String>,
    enabled: bool,
    detector: Option<ChordDetector>,
}

impl Core {
    /// Registers the clipboard the quick-translate reads use, once at start
    /// (CONTRACT section 7: no `CoreDeps` field). Without one, a chord reads
    /// nothing and emits nothing.
    pub fn set_clipboard(&self, clipboard: Arc<dyn Clipboard>) {
        *self.lock_clipboard() = Some(clipboard);
    }

    /// Registers the sink `on_quick_translate_text` is delivered to, once at
    /// start, exactly as `set_clipboard` registers the clipboard. Without
    /// one, the core emits nothing.
    pub fn set_quick_translate_events(&self, events: Arc<dyn QuickTranslateEvents>) {
        *self.lock_quick_translate_events() = Some(events);
    }

    /// Applies a quick-translate shortcut: the accelerator is checked against
    /// the registrar constraints (grammar plus primary modifier), and on
    /// success becomes the accelerator `chord_key_down` matches. `enabled`
    /// false keeps every key ignored. The OS-side registration and its
    /// failure dialogs belong to the apps.
    ///
    /// # Errors
    /// The registrar's verbatim `reason` when the accelerator fails its
    /// checks; the previous accelerator then stays active, unchanged
    /// (`quick-translate-controller.ts:169-180`).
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

    /// One normalized keydown forwarded by the UI: the injected clock
    /// stamps it and the detector decides, both synchronously on the
    /// caller's thread, exactly where the shipped key observer stamps and
    /// checks (`key-observer.ts:73`, `chord-detector.ts:31`), so keydowns
    /// delivered in order are always stamped in order. Returns whether this
    /// keydown completed a chord; only then is the deferred half worth
    /// running, and a dropped deferred half cancels that read (nothing else
    /// is outstanding). Disabled ignores every key.
    #[must_use]
    pub fn chord_key_down(&self, event: &KeyEvent) -> bool {
        let now_ms = self.clock.now_ms();
        self.lock_shortcut_state()
            .detector
            .as_mut()
            .is_some_and(|detector| detector.on_key_down(event, now_ms))
    }

    /// The chord's deferred half: waits 100 ms on the injected `Sleeper`,
    /// reads the clipboard on the blocking pool so a foreign implementation
    /// waiting on the UI process never occupies an async worker, trims,
    /// skips empty, and otherwise delivers `on_quick_translate_text` from
    /// the async context awaiting it, never from the keydown delivery
    /// (CONTRACT section 7; ADR-010). Each chord reads once; a read whose
    /// blocking task failed to join delivers nothing, like an implementation
    /// that answered with an empty clipboard.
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

    /// The tray Quick Translate entry: the same clipboard-to-event flow with
    /// no delay (`main-process.md` section 3, tray variant). Honors no
    /// shortcut state: the tray item is never disabled and the read is the
    /// explicit invocation ADR-010 requires; read and delivery run on the
    /// calling thread.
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
