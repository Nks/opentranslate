use std::sync::Arc;

use opentranslate_core::Clipboard;
use opentranslate_core::KeyEvent;
use opentranslate_core::QuickTranslateEvents;
use opentranslate_core::error::{CoreError, ErrorParts};

use crate::object::CoreObject;
use crate::runtime::spawn_detached;

#[uniffi::export]
impl CoreObject {
    /// Registers the clipboard the quick-translate reads use, once at start
    /// (CONTRACT section 7); without one, a chord reads nothing and emits
    /// nothing.
    pub fn set_clipboard(&self, clipboard: Arc<dyn Clipboard>) {
        self.core.set_clipboard(clipboard);
    }

    /// Registers the sink `on_quick_translate_text` is delivered to, once at
    /// start (CONTRACT section 7); without one, the core emits nothing. A
    /// chord's text arrives on a bridge-runtime thread, `quick_translate_now`
    /// text on the thread that called it; the implementation must return at
    /// once and hop to the app's main thread asynchronously (callback rule),
    /// never calling back into this object from inside the callback.
    pub fn set_quick_translate_events(&self, events: Arc<dyn QuickTranslateEvents>) {
        self.core.set_quick_translate_events(events);
    }

    /// Applies a quick-translate shortcut; on success `accelerator` becomes
    /// the one `chord_key_down` matches, and `enabled` false ignores every
    /// key. The key-support check and the OS-side registration stay in the
    /// app (CONTRACT section 7, ADR-016).
    ///
    /// # Errors
    /// `unknown` carrying the registrar's verbatim reason; the previous
    /// accelerator then stays active, unchanged.
    pub fn set_shortcut(&self, accelerator: String, enabled: bool) -> Result<(), CoreError> {
        self.core
            .set_shortcut(accelerator, enabled)
            .map_err(|reason| CoreError::Unknown(ErrorParts::app("Error", &reason)))
    }

    /// Forwards one normalized keydown from the app's key tap. The clock
    /// stamp and the chord check run synchronously on the calling thread, so
    /// keydowns forwarded serially from one key tap are always stamped in
    /// delivery order; only a fired chord's 100 ms wait plus clipboard read
    /// is spawned on the bridge's tokio runtime, and this call never waits
    /// on it (CONTRACT section 7).
    ///
    /// # Errors
    /// `unknown` when the core runtime is unavailable.
    #[allow(clippy::needless_pass_by_value)]
    pub fn chord_key_down(&self, event: KeyEvent) -> Result<(), CoreError> {
        if self.core.chord_key_down(&event) {
            let core = Arc::clone(&self.core);
            spawn_detached(async move { core.chord_clipboard_read().await })?;
        }
        Ok(())
    }

    /// The tray Quick Translate entry: reads the clipboard at once with no
    /// delay, honoring no shortcut state (ADR-010: this call is the
    /// explicit invocation). The clipboard read and the
    /// `on_quick_translate_text` delivery both run on the calling thread,
    /// so a tray handler delivers right there.
    pub fn quick_translate_now(&self) {
        self.core.quick_translate_now();
    }
}
