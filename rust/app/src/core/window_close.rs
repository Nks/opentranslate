//! The main-window close decision of `electron/main/main-window-close.ts:29-58`
//! (CONTRACT section 7): what to do with a close request, answered from the
//! `closeBehavior` the settings re-apply last put in force, exactly as the
//! shipped app answers from the value its app-settings applier applied
//! (`ipc-setup.ts:156-159`): no settings read, no disk access, no store
//! lock on the close path. The dialog copy, the window call and the
//! remember-a-choice persistence stay in the apps; the UI answers an `Ask`
//! by persisting `closeBehavior` through `settings_update` when the user
//! chose to remember, then hiding or quitting itself.

use std::sync::MutexGuard;
use std::sync::PoisonError;

use crate::core::Core;
use crate::types::settings::CloseBehavior;

/// The core's verdict on a main-window close request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "ffi", derive(uniffi::Enum))]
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
    /// Records the close behavior that is now in force, at the same moment
    /// the `apply_close_behavior` event is emitted after a settings write
    /// or reset (CONTRACT section 3 note 1); the seed at construction is
    /// the startup settings load.
    pub(crate) fn set_applied_close_behavior(&self, behavior: CloseBehavior) {
        *self.lock_applied_close_behavior() = behavior;
    }

    /// Applies the `main-window-close.ts` matrix, checked in that order, to
    /// the applied `closeBehavior`; answers from memory only.
    #[must_use]
    pub fn window_close_decision(&self, is_quitting: bool, tray_active: bool) -> CloseDecision {
        if is_quitting || !tray_active {
            return CloseDecision::Allow;
        }
        match *self.lock_applied_close_behavior() {
            CloseBehavior::Quit => CloseDecision::Allow,
            CloseBehavior::Hide => CloseDecision::Hide,
            CloseBehavior::Ask => CloseDecision::Ask,
        }
    }

    fn lock_applied_close_behavior(&self) -> MutexGuard<'_, CloseBehavior> {
        self.applied_close_behavior
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}
