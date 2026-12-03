use std::rc::Rc;

use super::copy;
use super::flow::{SettingsSession, rounded_milliseconds};
use super::ports::SavedChange;

impl SettingsSession {
    pub fn change_shortcut(self: &Rc<Self>, accelerator: &str) {
        if accelerator.is_empty() {
            self.host.toast_failure(copy::SHORTCUT_EMPTY);
            return;
        }
        {
            let mut state = self.state.borrow_mut();
            accelerator.clone_into(&mut state.app.shortcuts.quick_translate);
        }
        self.save_app_key("shortcuts");
    }

    pub fn change_shortcut_enabled(self: &Rc<Self>, enabled: bool) {
        self.state
            .borrow_mut()
            .app
            .shortcuts
            .quick_translate_enabled = enabled;
        self.save_app_key("shortcuts");
    }

    pub fn change_timeout(self: &Rc<Self>, milliseconds: f64) {
        self.state.borrow_mut().app.advanced.request_timeout_ms =
            rounded_milliseconds(milliseconds);
        self.save_app_key("advanced");
    }

    pub fn reset_settings<F>(self: &Rc<Self>, completion: F)
    where
        F: FnOnce(bool) + 'static,
    {
        let session = Rc::clone(self);
        self.port
            .settings_reset(Box::new(move |outcome| match outcome {
                Ok(snapshot) => {
                    session.state.borrow_mut().clear_read_only();
                    session.state.borrow_mut().clear_save_error();
                    session.clear_pending_saves();
                    session.state.borrow_mut().apply_snapshot(snapshot.clone());
                    session.host.toast(copy::RESET_SUCCESS_TOAST);
                    session.host.settings_saved(&SavedChange::Reset, &snapshot);
                    session.host.render();
                    session.probe_secret_presence();
                    completion(true);
                }
                Err(error) => {
                    session.report_failure(&error);
                    completion(false);
                }
            }));
    }
}
