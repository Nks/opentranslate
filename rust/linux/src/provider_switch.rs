use std::rc::Rc;
use std::sync::Arc;

use opentranslate_core::format_error_message;
use opentranslate_core::types::providers::ProviderSwitchResponse;

use crate::controller::{SwitchOrigin, TranslatorApp};
use crate::copy;
use crate::model::flow::needs_translate_after_switch;
use crate::model::reconcile::{pick_first_supported_target, reconcile_source, reconcile_target};
use crate::settings::SavedChange;

#[must_use]
pub(crate) fn unavailable_reason(response: &ProviderSwitchResponse) -> Option<String> {
    if response.capabilities.text_translation {
        return None;
    }
    Some(
        response
            .error
            .clone()
            .unwrap_or_else(|| copy::TEXT_TRANSLATION_UNSUPPORTED.to_owned()),
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SaveEffect {
    Start(String),
    Remembered,
    Ignored,
}

#[derive(Default)]
pub(crate) struct RememberedSave {
    waiting: Option<SavedChange>,
}

impl RememberedSave {
    pub(crate) fn remember(&mut self, change: &SavedChange) {
        self.waiting = Some(change.clone());
    }

    pub(crate) fn forget(&mut self) {
        self.waiting = None;
    }

    pub(crate) fn fired_after_settle(
        &mut self,
        settled_provider: &str,
        active_after: Option<&str>,
    ) -> Option<SavedChange> {
        let waiting = self.waiting.take()?;
        let waiting_id = saved_provider_id(&waiting)?;
        fires_after_settle(waiting_id, settled_provider, active_after).then_some(waiting)
    }
}

impl TranslatorApp {
    pub fn switch_provider(self: &Rc<Self>, provider_id: String) {
        self.switch_provider_then(provider_id, None);
    }

    pub(crate) fn switch_provider_then(
        self: &Rc<Self>,
        provider_id: String,
        then: Option<Rc<dyn Fn()>>,
    ) {
        self.cancel_debounce();
        let app = Rc::clone(self);
        self.run_provider_switch(
            provider_id,
            SwitchOrigin::User,
            Box::new(move |needs_translate| {
                if needs_translate {
                    app.schedule_translate();
                }
                app.render();
                if let Some(callback) = &then {
                    callback();
                }
            }),
        );
    }

    pub(crate) fn switch_for_save(self: &Rc<Self>, provider_id: String) {
        let app = Rc::clone(self);
        self.run_provider_switch(
            provider_id,
            SwitchOrigin::Save,
            Box::new(move |_| app.render()),
        );
    }

    fn run_provider_switch(
        self: &Rc<Self>,
        provider_id: String,
        origin: SwitchOrigin,
        on_settled: Box<dyn FnOnce(bool)>,
    ) {
        {
            let mut state = self.state.borrow_mut();
            state.provider_loading = true;
            state.banner_error = None;
            state.provider_unavailable_reason = None;
        }
        if origin == SwitchOrigin::User {
            self.remembered_save.borrow_mut().forget();
        }
        let previous = self.state.borrow().pair.clone();
        let started_without_active = self.state.borrow().active_provider_id.is_none();
        self.render();
        let sequence = self.provider_switch_sequence.get() + 1;
        self.provider_switch_sequence.set(sequence);
        *self.switch_in_flight.borrow_mut() = Some(provider_id.clone());
        let settled_provider = provider_id.clone();
        let core = Arc::clone(&self.core);
        let app = Rc::clone(self);
        self.bridge.submit(
            async move { core.provider_switch(&provider_id).await },
            move |outcome| {
                if switch_is_stale(app.provider_switch_sequence.get(), sequence) {
                    return;
                }
                *app.switch_in_flight.borrow_mut() = None;
                let mut state = app.state.borrow_mut();
                state.provider_loading = false;
                let succeeded = match outcome {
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
                        let unavailable = unavailable_reason(&result);
                        state.active_provider_id = Some(settled_provider.clone());
                        state.languages = result.languages;
                        state.capabilities = Some(result.capabilities);
                        state.pair.source = source;
                        state.pair.target = target;
                        state.banner_error = result.error;
                        state.provider_unavailable_reason = unavailable;
                        true
                    }
                    Err(error) => {
                        let formatted = format_error_message(&error);
                        state.capabilities = None;
                        state.languages = Vec::new();
                        state.banner_error = Some(formatted.short.clone());
                        state.provider_unavailable_reason = Some(formatted.short);
                        false
                    }
                };
                let needs_translate = needs_translate_after_switch(&state);
                drop(state);
                if persists_selection(origin, started_without_active, succeeded) {
                    app.persist_selection();
                }
                on_settled(needs_translate);
                app.drain_remembered_save(&settled_provider);
            },
        );
    }

    fn drain_remembered_save(self: &Rc<Self>, settled_provider: &str) {
        let active_after = self.state.borrow().active_provider_id.clone();
        let Some(change) = self
            .remembered_save
            .borrow_mut()
            .fired_after_settle(settled_provider, active_after.as_deref())
        else {
            return;
        };
        match change {
            SavedChange::Secret(_) => self.restart_secret_switch(change),
            SavedChange::Provider(provider_id) => self.switch_for_save(provider_id),
            SavedChange::App | SavedChange::Reset => {}
        }
    }
}

#[must_use]
pub(crate) fn save_effect(
    active: Option<&str>,
    in_flight: Option<&str>,
    enabled_ids: &[String],
    change: &SavedChange,
) -> SaveEffect {
    if let Some(saved) = saved_provider_id(change)
        && in_flight.is_some()
        && (in_flight == Some(saved) || active == Some(saved))
    {
        return SaveEffect::Remembered;
    }
    if in_flight.is_some() {
        return SaveEffect::Ignored;
    }
    saved_switch_choice(active, enabled_ids, change).map_or(SaveEffect::Ignored, SaveEffect::Start)
}

#[must_use]
fn saved_provider_id(change: &SavedChange) -> Option<&str> {
    match change {
        SavedChange::Provider(provider_id) | SavedChange::Secret(provider_id) => {
            Some(provider_id.as_str())
        }
        SavedChange::App | SavedChange::Reset => None,
    }
}

#[must_use]
fn fires_after_settle(
    waiting_id: &str,
    settled_provider: &str,
    active_after: Option<&str>,
) -> bool {
    waiting_id == settled_provider || active_after == Some(waiting_id)
}

#[must_use]
pub(crate) fn persists_selection(
    origin: SwitchOrigin,
    started_without_active: bool,
    succeeded: bool,
) -> bool {
    match origin {
        SwitchOrigin::User => true,
        SwitchOrigin::Save => started_without_active && succeeded,
    }
}

#[must_use]
pub(crate) fn switch_is_stale(current: u64, issued: u64) -> bool {
    current != issued
}

#[must_use]
pub(crate) fn saved_switch_choice(
    counted: Option<&str>,
    enabled_ids: &[String],
    change: &SavedChange,
) -> Option<String> {
    if let SavedChange::Provider(saved) | SavedChange::Secret(saved) = change
        && counted == Some(saved.as_str())
    {
        return Some(saved.clone());
    }
    if counted.is_some() {
        return None;
    }
    enabled_ids.first().cloned()
}

#[cfg(test)]
#[path = "provider_switch_reason_tests.rs"]
mod reason_tests;
