use std::sync::Arc;

use opentranslate_core::Clipboard;
use opentranslate_core::KeyEvent;
use opentranslate_core::QuickTranslateEvents;
use opentranslate_core::error::{CoreError, ErrorCategory};

use crate::object::CoreObject;
use crate::runtime::spawn_detached;

#[uniffi::export]
impl CoreObject {
    pub fn set_clipboard(&self, clipboard: Arc<dyn Clipboard>) {
        self.core.set_clipboard(clipboard);
    }

    pub fn set_quick_translate_events(&self, events: Arc<dyn QuickTranslateEvents>) {
        self.core.set_quick_translate_events(events);
    }

    pub fn set_shortcut(&self, accelerator: String, enabled: bool) -> Result<(), CoreError> {
        self.core
            .set_shortcut(accelerator, enabled)
            .map_err(|reason| CoreError::new(ErrorCategory::InternalAppError, reason))
    }

    #[allow(clippy::needless_pass_by_value)]
    pub fn chord_key_down(&self, event: KeyEvent) -> Result<(), CoreError> {
        if self.core.chord_key_down(&event) {
            let core = Arc::clone(&self.core);
            spawn_detached(async move { core.chord_clipboard_read().await })?;
        }
        Ok(())
    }

    pub fn quick_translate_now(&self) {
        self.core.quick_translate_now();
    }
}
