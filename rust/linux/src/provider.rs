use std::rc::Rc;
use std::time::Duration;

use glib::timeout_add_local_once;
use opentranslate_core::types::settings::SettingsSnapshot;
use opentranslate_core::{CoreError, format_error_message};

use crate::controller::TranslatorApp;
use crate::model::boot::{bootstrap_choice, enabled_provider_ids, hydrate_selection};
use crate::model::state::UiState;
use crate::provider_switch::{SaveEffect, save_effect};
use crate::settings::SavedChange;

const SECRET_SWITCH_QUIET: Duration = Duration::from_millis(600);

impl TranslatorApp {
    pub(crate) fn on_settings_loaded(
        self: &Rc<Self>,
        outcome: Result<SettingsSnapshot, CoreError>,
    ) {
        let snapshot = match outcome {
            Err(error) => {
                self.notify_failure(&format_error_message(&error).detail);
                return;
            }
            Ok(snapshot) => snapshot,
        };
        let choice = apply_start_state(&mut self.state.borrow_mut(), &snapshot);
        self.render();
        if let Some(provider_id) = choice {
            self.switch_provider(provider_id);
        }
    }

    pub(crate) fn settings_saved(
        self: &Rc<Self>,
        change: &SavedChange,
        snapshot: &SettingsSnapshot,
    ) {
        let choice = match change {
            SavedChange::Reset => {
                self.cancel_secret_switch();
                self.remembered_save.borrow_mut().forget();
                let sequence = self.provider_switch_sequence.get() + 1;
                self.provider_switch_sequence.set(sequence);
                *self.switch_in_flight.borrow_mut() = None;
                apply_reset_state(&mut self.state.borrow_mut(), snapshot)
            }
            SavedChange::App | SavedChange::Provider(_) => {
                adopt_saved_state(&mut self.state.borrow_mut(), snapshot);
                match self.save_effect_now(change) {
                    SaveEffect::Start(provider_id) => Some(provider_id),
                    SaveEffect::Remembered => {
                        self.remembered_save.borrow_mut().remember(change);
                        None
                    }
                    SaveEffect::Ignored => None,
                }
            }
            SavedChange::Secret(_) => None,
        };
        self.render();
        if let Some(provider_id) = choice {
            self.switch_for_save(provider_id);
        }
    }

    pub(crate) fn secret_saved(self: &Rc<Self>, provider_id: &str) {
        let change = SavedChange::Secret(provider_id.to_owned());
        match self.save_effect_now(&change) {
            SaveEffect::Start(_) => self.restart_secret_switch(change),
            SaveEffect::Remembered => self.remembered_save.borrow_mut().remember(&change),
            SaveEffect::Ignored => {}
        }
    }

    pub(crate) fn restart_secret_switch(self: &Rc<Self>, change: SavedChange) {
        self.cancel_secret_switch();
        let app = Rc::clone(self);
        let id = timeout_add_local_once(SECRET_SWITCH_QUIET, move || {
            app.forget_secret_switch();
            match app.save_effect_now(&change) {
                SaveEffect::Start(provider_id) => app.switch_for_save(provider_id),
                SaveEffect::Remembered => app.remembered_save.borrow_mut().remember(&change),
                SaveEffect::Ignored => {}
            }
        });
        *self.secret_switch.borrow_mut() = Some(id);
    }

    fn save_effect_now(&self, change: &SavedChange) -> SaveEffect {
        let enabled = self.state.borrow().enabled_provider_ids.clone();
        let active = self.state.borrow().active_provider_id.clone();
        let in_flight = self.switch_in_flight.borrow().clone();
        save_effect(active.as_deref(), in_flight.as_deref(), &enabled, change)
    }

    fn forget_secret_switch(&self) {
        *self.secret_switch.borrow_mut() = None;
    }

    pub(crate) fn cancel_secret_switch(&self) {
        let pending = self.secret_switch.borrow_mut().take();
        if let Some(id) = pending {
            id.remove();
        }
    }
}

fn adopt_saved_state(state: &mut UiState, snapshot: &SettingsSnapshot) {
    state.enabled_provider_ids = enabled_provider_ids(&state.descriptors, &snapshot.providers);
    state.debounce_ms = f64::from(snapshot.app.debounce_ms);
}

fn apply_start_state(state: &mut UiState, snapshot: &SettingsSnapshot) -> Option<String> {
    adopt_saved_state(state, snapshot);
    let hydrated = hydrate_selection(&state.descriptors, &snapshot.app.active_provider);
    state.active_provider_id = hydrated.active_provider_id;
    state.pair.source = hydrated.source;
    state.pair.target = hydrated.target;
    state
        .target_history
        .clone_from(&snapshot.app.target_history);
    bootstrap_choice(
        &state.descriptors,
        &state.enabled_provider_ids.clone(),
        state.active_provider_id.as_ref(),
    )
}

fn apply_reset_state(state: &mut UiState, snapshot: &SettingsSnapshot) -> Option<String> {
    state.provider_loading = false;
    let choice = apply_start_state(state, snapshot);
    if choice.is_none() {
        state.languages = Vec::new();
        state.capabilities = None;
        state.banner_error = None;
        state.provider_unavailable_reason = None;
    }
    choice
}

#[cfg(test)]
#[path = "provider_test_fixtures.rs"]
mod fixtures;

#[cfg(test)]
#[path = "provider_reset_tests.rs"]
mod reset_tests;

#[cfg(test)]
#[path = "provider_save_tests.rs"]
mod save_tests;

#[cfg(test)]
#[path = "provider_tests.rs"]
mod tests;
