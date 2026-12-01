#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ResetEffect {
    BeginReset,
    KeepOpen,
    ReenableCancel,
    CloseDialog,
}

#[derive(Default)]
pub struct ResetFlow {
    open: bool,
    resetting: bool,
}

impl ResetFlow {
    pub fn open_dialog(&mut self) -> bool {
        if self.open {
            return false;
        }
        self.open = true;
        true
    }

    #[cfg(test)]
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn on_response(&mut self, confirmed: bool) -> ResetEffect {
        if self.resetting {
            return ResetEffect::KeepOpen;
        }
        if !confirmed {
            self.open = false;
            return ResetEffect::CloseDialog;
        }
        self.resetting = true;
        ResetEffect::BeginReset
    }

    pub fn on_close_request(&mut self) -> ResetEffect {
        if self.resetting {
            return ResetEffect::KeepOpen;
        }
        self.open = false;
        ResetEffect::CloseDialog
    }

    pub fn on_completed(&mut self, success: bool) -> ResetEffect {
        self.resetting = false;
        if success {
            self.open = false;
            return ResetEffect::CloseDialog;
        }
        ResetEffect::ReenableCancel
    }
}

#[cfg(test)]
#[path = "reset_tests.rs"]
mod tests;
