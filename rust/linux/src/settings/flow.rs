use std::cell::RefCell;
use std::rc::Rc;

use opentranslate_core::types::settings::{
    AppSettings, HistoryRetentionMode, SettingsPatch, SettingsSnapshot, Theme,
};
use opentranslate_core::{CoreError, Thrown, format_error_message};
use serde_json::{Map, Value};

use super::copy;
use super::ports::{SavedChange, SettingsHost, SettingsPort};
use super::state::SettingsState;

pub(super) struct SaveItems {
    pub(super) app_keys: Vec<String>,
    pub(super) provider_ids: Vec<String>,
}

pub struct SettingsSession {
    pub port: Rc<dyn SettingsPort>,
    pub state: Rc<RefCell<SettingsState>>,
    pub host: Rc<dyn SettingsHost>,
    pending_app_keys: RefCell<Vec<String>>,
    pending_provider_ids: RefCell<Vec<String>>,
}

impl SettingsSession {
    #[must_use]
    pub fn new(
        port: Rc<dyn SettingsPort>,
        state: Rc<RefCell<SettingsState>>,
        host: Rc<dyn SettingsHost>,
    ) -> Rc<Self> {
        Rc::new(Self {
            port,
            state,
            host,
            pending_app_keys: RefCell::new(Vec::new()),
            pending_provider_ids: RefCell::new(Vec::new()),
        })
    }

    pub fn load(self: &Rc<Self>) {
        let descriptors = self.port.providers_list();
        self.state.borrow_mut().descriptors = descriptors;
        let session = Rc::clone(self);
        self.port.settings_get(Box::new(move |outcome| {
            match outcome {
                Ok(snapshot) => {
                    session.state.borrow_mut().apply_snapshot(snapshot);
                    session.clear_pending_saves();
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
        self.save_app_key("theme");
    }

    pub fn change_debounce(self: &Rc<Self>, value: f64) {
        self.state.borrow_mut().app.debounce_ms = rounded_milliseconds(value);
        self.save_app_key("debounceMs");
    }

    pub fn change_history_enabled(self: &Rc<Self>, enabled: bool) {
        self.state.borrow_mut().app.history_enabled = enabled;
        self.save_app_key("historyEnabled");
    }

    pub fn change_retention(self: &Rc<Self>, mode: HistoryRetentionMode) {
        self.state.borrow_mut().app.history_retention_mode = mode;
        self.save_app_key("historyRetentionMode");
    }

    pub(super) fn save_app_key(self: &Rc<Self>, key: &str) {
        let app_keys = merged_app_keys(&self.pending_app_keys.borrow(), key);
        let provider_ids = self.pending_provider_ids.borrow().clone();
        let app_patch = {
            let state = self.state.borrow();
            app_patch_for(&state.app, &app_keys)
        };
        let provider_patch = {
            let state = self.state.borrow();
            slices_patch_for(&state, &provider_ids)
        };
        let patch = SettingsPatch {
            app: app_patch,
            providers: provider_patch,
        };
        let sent = SaveItems {
            app_keys,
            provider_ids,
        };
        self.submit_update(patch, sent);
    }

    pub(super) fn submit_update(self: &Rc<Self>, patch: SettingsPatch, sent: SaveItems) {
        let session = Rc::clone(self);
        self.port.settings_update(
            patch,
            Box::new(move |outcome| {
                session.after_save(outcome, &sent);
                session.host.render();
            }),
        );
    }

    pub(super) fn current_pending_app_keys(&self) -> Vec<String> {
        self.pending_app_keys.borrow().clone()
    }

    pub(super) fn current_pending_provider_ids(&self) -> Vec<String> {
        self.pending_provider_ids.borrow().clone()
    }

    pub(super) fn is_pending_provider(&self, provider_id: &str) -> bool {
        self.pending_provider_ids
            .borrow()
            .iter()
            .any(|id| id == provider_id)
    }

    fn after_save(self: &Rc<Self>, outcome: Result<SettingsSnapshot, CoreError>, sent: &SaveItems) {
        match outcome {
            Ok(snapshot) => {
                self.state.borrow_mut().clear_read_only();
                self.state.borrow_mut().clear_save_error();
                self.settle_pending_saves(sent);
                self.host.toast_saved();
                self.post_saved_changes(sent, &snapshot);
            }
            Err(error) => {
                let is_write_block = error.parts().app_text.starts_with(copy::WRITE_BLOCK_PREFIX);
                if is_write_block {
                    let note = error.parts().message.clone();
                    self.state.borrow_mut().note_read_only(&note);
                    self.retain_pending_saves(sent);
                }
                let note = format!("{}{}", copy::SAVE_ERROR_PREFIX, error.parts().message);
                self.state.borrow_mut().note_save_error(&note);
                self.report_failure(&error);
            }
        }
    }

    fn post_saved_changes(self: &Rc<Self>, sent: &SaveItems, snapshot: &SettingsSnapshot) {
        for provider_id in &sent.provider_ids {
            let change = SavedChange::Provider(provider_id.clone());
            self.host.settings_saved(&change, snapshot);
        }
        if !sent.app_keys.is_empty() {
            self.host.settings_saved(&SavedChange::App, snapshot);
        }
    }

    pub(super) fn report_failure(self: &Rc<Self>, error: &CoreError) {
        let formatted = format_error_message(Thrown::Core(error));
        self.host.toast_failure(&formatted.detail);
    }

    pub(super) fn toast_message(self: &Rc<Self>, message: &str) {
        self.host.toast_failure(message);
    }

    pub(super) fn clear_pending_saves(self: &Rc<Self>) {
        self.pending_app_keys.borrow_mut().clear();
        self.pending_provider_ids.borrow_mut().clear();
    }

    fn settle_pending_saves(&self, sent: &SaveItems) {
        self.pending_app_keys
            .borrow_mut()
            .retain(|key| !sent.app_keys.iter().any(|sent_key| sent_key == key));
        self.pending_provider_ids
            .borrow_mut()
            .retain(|id| !sent.provider_ids.iter().any(|sent_id| sent_id == id));
    }

    fn retain_pending_saves(&self, sent: &SaveItems) {
        let mut app_keys = self.pending_app_keys.borrow_mut();
        for key in &sent.app_keys {
            push_unique(&mut app_keys, key);
        }
        let mut provider_ids = self.pending_provider_ids.borrow_mut();
        for id in &sent.provider_ids {
            push_unique(&mut provider_ids, id);
        }
    }
}

pub(super) fn push_unique(items: &mut Vec<String>, value: &str) {
    if !items.iter().any(|existing| existing == value) {
        items.push(value.to_owned());
    }
}

#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub(super) fn rounded_milliseconds(value: f64) -> u32 {
    value.round().clamp(0.0, f64::from(u32::MAX)) as u32
}

fn merged_app_keys(pending: &[String], key: &str) -> Vec<String> {
    let mut keys = Vec::new();
    push_unique(&mut keys, key);
    for pending_key in pending {
        push_unique(&mut keys, pending_key);
    }
    keys
}

#[must_use]
fn app_key_value(app: &AppSettings, key: &str) -> Option<Value> {
    match key {
        "theme" => serde_json::to_value(app.theme).ok(),
        "debounceMs" => serde_json::to_value(app.debounce_ms).ok(),
        "historyEnabled" => Some(Value::Bool(app.history_enabled)),
        "historyRetentionMode" => serde_json::to_value(app.history_retention_mode).ok(),
        "shortcuts" => serde_json::to_value(&app.shortcuts).ok(),
        "advanced" => serde_json::to_value(&app.advanced).ok(),
        _ => None,
    }
}

pub(super) fn app_patch_for(app: &AppSettings, keys: &[String]) -> Option<Value> {
    let mut app_patch = Map::new();
    for key in keys {
        if let Some(value) = app_key_value(app, key) {
            app_patch.insert(key.clone(), value);
        }
    }
    (!app_patch.is_empty()).then_some(Value::Object(app_patch))
}

pub(super) fn slices_patch_for(state: &SettingsState, ids: &[String]) -> Option<Value> {
    if ids.is_empty() {
        return None;
    }
    let mut providers = Map::new();
    for id in ids {
        providers.insert(id.clone(), Value::Object(state.slice(id)));
    }
    Some(Value::Object(providers))
}

#[cfg(test)]
#[path = "flow_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "pending_tests.rs"]
mod pending;

#[cfg(test)]
#[path = "late_save_tests.rs"]
mod late_saves;

#[cfg(test)]
#[path = "flow_reset_tests.rs"]
mod reset_tests;
