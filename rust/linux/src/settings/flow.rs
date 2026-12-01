use std::cell::RefCell;
use std::rc::Rc;

use opentranslate_core::types::js_number::JsNumber;
use opentranslate_core::types::settings::{
    HistoryRetentionMode, SettingsPatch, SettingsSnapshot, Theme,
};
use opentranslate_core::{CoreError, Thrown, format_error_message};
use serde_json::{Map, Value};

use super::copy;
use super::ports::{SettingsHost, SettingsPort};
use super::state::SettingsState;

pub struct SettingsSession {
    pub port: Rc<dyn SettingsPort>,
    pub state: Rc<RefCell<SettingsState>>,
    pub host: Rc<dyn SettingsHost>,
}

impl SettingsSession {
    #[must_use]
    pub fn new(
        port: Rc<dyn SettingsPort>,
        state: Rc<RefCell<SettingsState>>,
        host: Rc<dyn SettingsHost>,
    ) -> Rc<Self> {
        Rc::new(Self { port, state, host })
    }

    pub fn load(self: &Rc<Self>) {
        let descriptors = self.port.providers_list();
        self.state.borrow_mut().descriptors = descriptors;
        let session = Rc::clone(self);
        self.port.settings_get(Box::new(move |outcome| {
            match outcome {
                Ok(snapshot) => {
                    session.state.borrow_mut().apply_snapshot(snapshot);
                    session.probe_secret_presence();
                }
                Err(error) => session.report_failure(&error),
            }
            session.host.render();
        }));
    }

    pub fn probe_secret_presence(self: &Rc<Self>) {
        let descriptors = self.state.borrow().descriptors.clone();
        for descriptor in descriptors
            .iter()
            .filter(|descriptor| !descriptor.secret_fields.is_empty())
        {
            let provider_id = descriptor.id.clone();
            let session = Rc::clone(self);
            self.port.secrets_test(
                provider_id.clone(),
                Box::new(move |outcome| {
                    if let Ok(response) = outcome {
                        session
                            .state
                            .borrow_mut()
                            .set_secret_presence(&provider_id, response.present);
                        session.host.render();
                    }
                }),
            );
        }
    }

    pub fn change_theme(self: &Rc<Self>, theme: Theme) {
        self.state.borrow_mut().app.theme = theme;
        let value = serde_json::to_value(theme).unwrap_or(Value::Null);
        self.save_app_value("theme", value, false);
    }

    pub fn change_debounce(self: &Rc<Self>, value: f64) {
        self.state.borrow_mut().app.debounce_ms = JsNumber::new(value);
        let patch_value = serde_json::to_value(JsNumber::new(value)).unwrap_or(Value::Null);
        self.save_app_value("debounceMs", patch_value, true);
    }

    pub fn change_history_enabled(self: &Rc<Self>, enabled: bool) {
        self.state.borrow_mut().app.history_enabled = enabled;
        self.save_app_value("historyEnabled", Value::Bool(enabled), false);
    }

    pub fn change_retention(self: &Rc<Self>, mode: HistoryRetentionMode) {
        self.state.borrow_mut().app.history_retention_mode = mode;
        let value = serde_json::to_value(mode).unwrap_or(Value::Null);
        self.save_app_value("historyRetentionMode", value, false);
    }

    pub(super) fn save_app_value(self: &Rc<Self>, key: &str, value: Value, posts_change: bool) {
        let mut app = Map::new();
        app.insert(key.to_owned(), value);
        let patch = SettingsPatch {
            app: Some(Value::Object(app)),
            providers: None,
        };
        self.submit_update(patch, posts_change, None);
    }

    pub(super) fn submit_update(
        self: &Rc<Self>,
        patch: SettingsPatch,
        posts_change: bool,
        reapply_provider: Option<String>,
    ) {
        let session = Rc::clone(self);
        self.port.settings_update(
            patch,
            Box::new(move |outcome| {
                session.after_save(outcome, posts_change, reapply_provider);
                session.host.render();
            }),
        );
    }

    fn after_save(
        self: &Rc<Self>,
        outcome: Result<SettingsSnapshot, CoreError>,
        posts_change: bool,
        reapply_provider: Option<String>,
    ) {
        match outcome {
            Ok(_) => {
                self.state.borrow_mut().clear_read_only();
                self.state.borrow_mut().clear_save_error();
                self.host.toast_saved();
                if posts_change {
                    self.host.reload_main_window();
                }
                if let Some(provider_id) = reapply_provider {
                    self.reapply_provider(&provider_id);
                }
            }
            Err(error) => {
                let is_write_block = error.parts().app_text.starts_with(copy::WRITE_BLOCK_PREFIX);
                if is_write_block {
                    let note = error.parts().message.clone();
                    self.state.borrow_mut().note_read_only(&note);
                }
                let note = format!("{}{}", copy::SAVE_ERROR_PREFIX, error.parts().message);
                self.state.borrow_mut().note_save_error(&note);
                self.report_failure(&error);
            }
        }
    }

    pub(super) fn report_failure(self: &Rc<Self>, error: &CoreError) {
        let formatted = format_error_message(Thrown::Core(error));
        self.host.toast_failure(&formatted.detail);
    }
}

#[cfg(test)]
#[path = "flow_tests.rs"]
mod tests;
