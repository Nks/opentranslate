//! The main-window close decision of `electron/main/main-window-close.ts:29-58`
//! (CONTRACT section 7): what to do with a close request for the current
//! settings' `closeBehavior`. The dialog copy, the window call and the
//! remember-a-choice persistence stay in the apps; the UI answers an `Ask`
//! by persisting `closeBehavior` through `settings_update` when the user
//! chose to remember, then hiding or quitting itself.

use crate::core::Core;
use crate::types::settings::CloseBehavior;

/// The core's verdict on a main-window close request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseDecision {
    /// Let the window close.
    Allow,
    /// Keep the window alive, hidden.
    Hide,
    /// Keep the window alive and ask the user (CONTRACT section 7: the UI's
    /// cue to show the dialog).
    Ask,
}

impl Core {
    /// Applies the `main-window-close.ts` matrix, checked in that order, to
    /// the current settings' `closeBehavior`.
    #[must_use]
    pub fn window_close_decision(&self, is_quitting: bool, tray_active: bool) -> CloseDecision {
        if is_quitting || !tray_active {
            return CloseDecision::Allow;
        }
        match self.current_close_behavior() {
            CloseBehavior::Quit => CloseDecision::Allow,
            CloseBehavior::Hide => CloseDecision::Hide,
            CloseBehavior::Ask => CloseDecision::Ask,
        }
    }

    fn current_close_behavior(&self) -> CloseBehavior {
        self.settings
            .settings_get()
            .map_or(CloseBehavior::Ask, |snapshot| snapshot.app.close_behavior)
    }
}
