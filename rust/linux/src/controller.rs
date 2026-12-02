use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use glib::timeout_add_local_once;
use gtk::prelude::*;
use opentranslate_core::Core;
use opentranslate_core::types::history::HistoryEntry;
use opentranslate_core::types::js_template_string;
use opentranslate_core::types::translation::SourceLanguageSelection;
use serde_json::Value;

use crate::bridge::AsyncBridge;
use crate::build::build_window;
use crate::model::flow::{SwitchTranslatePolicy, prepare_translate_request, translate_input};
use crate::model::language_rows::AUTO_PAYLOAD;
use crate::model::notice::failure_toast;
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
    session_listeners: RefCell<Vec<Rc<dyn Fn()>>>,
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
            session_listeners: RefCell::new(Vec::new()),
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
        self.notify_session();
    }

    pub(crate) fn subscribe_session<F>(&self, listener: F)
    where
        F: Fn() + 'static,
    {
        self.session_listeners.borrow_mut().push(Rc::new(listener));
    }

    fn notify_session(&self) {
        let listeners = self.session_listeners.borrow().clone();
        for listener in listeners {
            listener();
        }
    }

    pub(crate) fn notify_failure(&self, description: &str) {
        self.widgets.toasts.add_toast(failure_toast(description));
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
        self.widgets
            .banner
            .dismiss
            .connect_clicked(move |_| app.dismiss_banner());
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
        self.load_session(SwitchTranslatePolicy::TranslateWhenTextPresent);
    }

    pub(crate) fn reload_from_settings(self: &Rc<Self>) {
        self.load_session(SwitchTranslatePolicy::KeepExistingTranslation);
    }

    fn load_session(self: &Rc<Self>, policy: SwitchTranslatePolicy) {
        self.state.borrow_mut().descriptors = self.core.providers_list();
        self.render();
        let core = Arc::clone(&self.core);
        let app = Rc::clone(self);
        self.bridge
            .submit(async move { core.settings_get() }, move |outcome| {
                app.on_settings_loaded(outcome, policy);
            });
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
        let id = timeout_add_local_once(delay, move || {
            app.forget_debounce();
            app.execute_translate();
        });
        *self.debounce_id.borrow_mut() = Some(id);
    }

    pub fn cancel_debounce(&self) {
        let pending = self.debounce_id.borrow_mut().take();
        if let Some(id) = pending {
            id.remove();
        }
    }

    fn forget_debounce(&self) {
        *self.debounce_id.borrow_mut() = None;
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

    pub(crate) fn dismiss_banner(self: &Rc<Self>) {
        self.state.borrow_mut().banner_error = None;
        self.render();
    }

    pub(crate) fn apply_reopen(self: &Rc<Self>, entry: &HistoryEntry) {
        {
            let mut state = self.state.borrow_mut();
            state.source_text = js_template_string(Some(&entry.source_text));
            state.translated_text = js_template_string(Some(&entry.translated_text));
            if !matches!(entry.source_language_code, Value::Null) {
                let code = js_template_string(Some(&entry.source_language_code));
                if !code.is_empty() {
                    state.pair.source = SourceLanguageSelection::Explicit { code };
                }
            }
            state.pair.target = match &entry.target_language_code {
                Value::Null => None,
                value => Some(js_template_string(Some(value))),
            };
        }
        self.render();
        self.persist_selection();
    }
}
