use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use glib::timeout_add_local_once;
use gtk::prelude::*;
use opentranslate_core::types::providers::ProviderSwitchRequest;
use opentranslate_core::types::settings::SettingsSnapshot;
use opentranslate_core::{Core, CoreError, Thrown, format_error_message};
use serde_json::json;

use crate::bridge::AsyncBridge;
use crate::build::build_window;
use crate::model::boot::{bootstrap_choice, enabled_provider_ids, hydrate_selection};
use crate::model::flow::{
    needs_translate_after_switch, prepare_translate_request, translate_input,
};
use crate::model::language_rows::AUTO_PAYLOAD;
use crate::model::notice::failure_notice;
use crate::model::reconcile::{pick_first_supported_target, reconcile_source, reconcile_target};
use crate::model::state::UiState;
use crate::render::render_all;
use crate::widgets::TranslatorWidgets;

pub struct TranslatorApp {
    pub(crate) core: Arc<Core>,
    pub(crate) bridge: Rc<AsyncBridge>,
    pub(crate) widgets: TranslatorWidgets,
    pub(crate) state: RefCell<UiState>,
    debounce_id: RefCell<Option<glib::SourceId>>,
    syncing: Cell<bool>,
}

impl TranslatorApp {
    pub fn new(
        core: Arc<Core>,
        bridge: Rc<AsyncBridge>,
        app: &libadwaita::Application,
    ) -> Rc<Self> {
        let widgets = build_window(app);
        let this = Rc::new(Self {
            core,
            bridge,
            widgets,
            state: RefCell::new(UiState::initial()),
            debounce_id: RefCell::new(None),
            syncing: Cell::new(false),
        });
        this.wire_signals();
        this.render();
        this
    }

    pub(crate) fn render(&self) {
        let snapshot = self.state.borrow().clone();
        self.syncing.set(true);
        render_all(&self.widgets, &snapshot);
        self.syncing.set(false);
    }

    pub(crate) fn notify_failure(&self, description: &str) {
        let notice = failure_notice(description.to_owned());
        let toast = libadwaita::Toast::new(notice.title);
        toast.set_property("description", notice.description.as_str());
        self.widgets.toasts.add_toast(toast);
    }

    pub fn window_present(&self) {
        self.widgets.window.present();
    }

    pub fn focus_input(&self) {
        self.widgets.input.view.grab_focus();
    }

    fn wire_signals(self: &Rc<Self>) {
        let buffer = self.widgets.input.view.buffer();
        let app = Rc::clone(self);
        buffer.connect_changed(move |buffer| {
            if app.syncing.get() {
                return;
            }
            let text = buffer
                .text(&buffer.start_iter(), &buffer.end_iter(), false)
                .to_string();
            app.on_source_text(text);
        });
        let app = Rc::clone(self);
        self.widgets
            .header
            .provider
            .on_pick(move |id| app.switch_provider(id));
        let app = Rc::clone(self);
        self.widgets.header.source.on_pick(move |payload| {
            let picked = (payload != AUTO_PAYLOAD).then_some(payload.as_str());
            app.change_source(picked);
        });
        let app = Rc::clone(self);
        self.widgets
            .header
            .target
            .on_pick(move |payload| app.change_target(Some(payload.as_str())));
        let app = Rc::clone(self);
        self.widgets
            .header
            .swap
            .connect_clicked(move |_| app.do_swap());
        let app = Rc::clone(self);
        self.widgets
            .input
            .clear
            .connect_clicked(move |_| app.do_clear());
        let app = Rc::clone(self);
        self.widgets
            .output
            .copy
            .connect_clicked(move |_| app.do_copy_output());
        let app = Rc::clone(self);
        self.widgets
            .output
            .copied
            .connect_clicked(move |_| app.do_copy_output());
        let app = Rc::clone(self);
        self.widgets.banner.dismiss.connect_clicked(move |_| {
            app.state.borrow_mut().banner_error = None;
            app.render();
        });
        let app = Rc::clone(self);
        self.widgets
            .status
            .retry
            .connect_clicked(move |_| app.schedule_translate());
        let app = Rc::clone(self);
        self.widgets
            .status
            .toggle_show
            .connect_clicked(move |_| app.toggle_details());
        let app = Rc::clone(self);
        self.widgets
            .status
            .toggle_hide
            .connect_clicked(move |_| app.toggle_details());
        let app = Rc::clone(self);
        self.widgets
            .status
            .copy_detail
            .connect_clicked(move |_| app.do_copy_detail());
    }

    pub fn boot(self: &Rc<Self>) {
        self.state.borrow_mut().descriptors = self.core.providers_list();
        self.render();
        let core = Arc::clone(&self.core);
        let app = Rc::clone(self);
        self.bridge
            .submit(async move { core.settings_get() }, move |outcome| {
                app.on_settings_loaded(outcome);
            });
    }

    fn on_settings_loaded(self: &Rc<Self>, outcome: Result<SettingsSnapshot, CoreError>) {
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
            state.debounce_ms = snapshot.app.debounce_ms.value();
            bootstrap_choice(
                &state.descriptors,
                &state.enabled_provider_ids.clone(),
                state.active_provider_id.as_ref(),
            )
        };
        self.render();
        if let Some(provider_id) = choice {
            self.switch_provider(provider_id);
        }
    }

    fn on_source_text(self: &Rc<Self>, text: String) {
        if self.state.borrow().source_text == text {
            return;
        }
        self.state.borrow_mut().source_text = text;
        self.render();
        self.schedule_translate();
    }

    pub fn schedule_translate(self: &Rc<Self>) {
        self.cancel_debounce();
        let delay = self.state.borrow().debounce_duration();
        let app = Rc::clone(self);
        let id = timeout_add_local_once(delay, move || app.execute_translate());
        *self.debounce_id.borrow_mut() = Some(id);
    }

    pub fn cancel_debounce(&self) {
        let pending = self.debounce_id.borrow_mut().take();
        if let Some(id) = pending {
            id.remove();
        }
    }

    pub fn execute_translate(self: &Rc<Self>) {
        let prepared = prepare_translate_request(&mut self.state.borrow_mut());
        if !prepared {
            self.render();
            return;
        }
        let input = translate_input(&self.state.borrow());
        self.render();
        let core = Arc::clone(&self.core);
        let app = Rc::clone(self);
        self.bridge.submit(
            async move { core.translate(&input).await },
            move |outcome| match outcome {
                Ok(None) => {
                    app.state.borrow_mut().translate_loading = false;
                    app.render();
                }
                Ok(Some(output)) => app.finish_translate_success(&output),
                Err(error) => app.finish_translate_error(&error),
            },
        );
    }

    pub fn switch_provider(self: &Rc<Self>, provider_id: String) {
        self.cancel_debounce();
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
                let schedule = needs_translate_after_switch(&state);
                drop(state);
                app.persist_selection();
                if schedule {
                    app.schedule_translate();
                }
                app.render();
            },
        );
    }
}
