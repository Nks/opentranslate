use std::rc::Rc;
use std::sync::Arc;

use opentranslate_core::types::providers::ProviderSwitchRequest;
use opentranslate_core::types::settings::SettingsSnapshot;
use opentranslate_core::{CoreError, Thrown, format_error_message};
use serde_json::json;

use crate::controller::TranslatorApp;
use crate::model::boot::{bootstrap_choice, enabled_provider_ids, hydrate_selection};
use crate::model::flow::{SwitchTranslatePolicy, keeps_pending_debounce, schedules_after_switch};
use crate::model::reconcile::{pick_first_supported_target, reconcile_source, reconcile_target};

impl TranslatorApp {
    pub(crate) fn on_settings_loaded(
        self: &Rc<Self>,
        outcome: Result<SettingsSnapshot, CoreError>,
        policy: SwitchTranslatePolicy,
    ) {
        let snapshot = match outcome {
            Err(error) => {
                self.notify_failure(&format_error_message(Thrown::Core(&error)).detail);
                return;
            }
            Ok(snapshot) => snapshot,
        };
        let choice = {
            let mut state = self.state.borrow_mut();
            state.enabled_provider_ids =
                enabled_provider_ids(&state.descriptors, &snapshot.providers);
            let hydrated = hydrate_selection(&state.descriptors, &snapshot.app.active_provider);
            state.active_provider_id = hydrated.active_provider_id;
            state.pair.source = hydrated.source;
            state.pair.target = hydrated.target;
            state.target_history = snapshot.app.target_history;
            state.debounce_ms = f64::from(snapshot.app.debounce_ms);
            bootstrap_choice(
                &state.descriptors,
                &state.enabled_provider_ids.clone(),
                state.active_provider_id.as_ref(),
            )
        };
        self.render();
        if let Some(provider_id) = choice {
            self.switch_provider_with(provider_id, None, policy);
        }
    }

    pub fn switch_provider(self: &Rc<Self>, provider_id: String) {
        self.switch_provider_with(
            provider_id,
            None,
            SwitchTranslatePolicy::TranslateWhenTextPresent,
        );
    }

    pub(crate) fn switch_provider_then(
        self: &Rc<Self>,
        provider_id: String,
        then: Option<Rc<dyn Fn()>>,
    ) {
        self.switch_provider_with(
            provider_id,
            then,
            SwitchTranslatePolicy::TranslateWhenTextPresent,
        );
    }

    fn switch_provider_with(
        self: &Rc<Self>,
        provider_id: String,
        then: Option<Rc<dyn Fn()>>,
        policy: SwitchTranslatePolicy,
    ) {
        if !keeps_pending_debounce(policy) {
            self.cancel_debounce();
        }
        {
            let mut state = self.state.borrow_mut();
            state.provider_loading = true;
            state.banner_error = None;
        }
        let previous = self.state.borrow().pair.clone();
        self.render();
        let request = ProviderSwitchRequest {
            provider_id: Some(json!(provider_id.clone())),
        };
        let core = Arc::clone(&self.core);
        let app = Rc::clone(self);
        self.bridge.submit(
            async move { core.provider_switch(&request).await },
            move |outcome| {
                let mut state = app.state.borrow_mut();
                state.provider_loading = false;
                match outcome {
                    Ok(result) => {
                        let source = reconcile_source(
                            &previous.source,
                            &result.selection.source,
                            &result.languages,
                        );
                        let reconciled = reconcile_target(
                            previous.target.as_ref(),
                            result.selection.target.as_ref(),
                            &result.languages,
                        );
                        let target = pick_first_supported_target(reconciled, &result.languages);
                        state.active_provider_id = Some(provider_id);
                        state.languages = result.languages;
                        state.capabilities = Some(result.capabilities);
                        state.pair.source = source;
                        state.pair.target = target;
                        state.banner_error = result.error;
                    }
                    Err(error) => {
                        state.capabilities = None;
                        state.languages = Vec::new();
                        state.banner_error = Some(format_error_message(Thrown::Core(&error)).short);
                    }
                }
                let schedule = schedules_after_switch(policy, &state);
                drop(state);
                app.persist_selection();
                if schedule {
                    app.schedule_translate();
                }
                app.render();
                if let Some(callback) = then {
                    callback();
                }
            },
        );
    }
}
