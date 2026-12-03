use std::sync::MutexGuard;
use std::sync::PoisonError;

use crate::core::Core;
use crate::types::settings::CloseBehavior;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "ffi", derive(uniffi::Enum))]
pub enum CloseDecision {
    Allow,
    Hide,
    Ask,
}

impl Core {
    pub(crate) fn set_applied_close_behavior(&self, behavior: CloseBehavior) {
        *self.lock_applied_close_behavior() = behavior;
    }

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
