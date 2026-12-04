use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use glib::timeout_add_local_once;
use gtk::gdk::prelude::*;
use opentranslate_core::format_error_message;
use opentranslate_core::types::settings::{
    ActiveProviderPatch, AppSettingsPatch, ClearableText, SettingsPatch,
};

use crate::controller::TranslatorApp;
use crate::model::flow::{apply_translate_error, clear_input, swap};
use crate::model::history_mru::push_target_history;
use crate::model::outcome::{apply_success, auto_switch_candidate, history_request};
use crate::model::pair::{apply_source_change, apply_target_change};
use crate::model::state::UiState;
use opentranslate_core::CoreError;
use opentranslate_core::types::translation::TranslationOutput;

const COPIED_DURATION: Duration = Duration::from_millis(2000);

impl TranslatorApp {
    pub fn change_source(self: &Rc<Self>, picked: Option<&str>) {
        self.change_source_with(picked, true);
    }

    pub(crate) fn change_source_persist_only(self: &Rc<Self>, picked: Option<&str>) {
        self.change_source_with(picked, false);
    }

    fn change_source_with(self: &Rc<Self>, picked: Option<&str>, schedule: bool) {
        {
            let mut state = self.state.borrow_mut();
            state.pair = apply_source_change(&state.pair, picked);
        }
        self.render();
        self.persist_selection();
        if schedule {
            self.schedule_translate();
        }
    }

    pub fn change_target(self: &Rc<Self>, picked: Option<&str>) {
        self.change_target_with(picked, true);
    }

    pub(crate) fn change_target_persist_only(self: &Rc<Self>, picked: Option<&str>) {
        self.change_target_with(picked, false);
    }

    fn change_target_with(self: &Rc<Self>, picked: Option<&str>, schedule: bool) {
        let history = {
            let mut state = self.state.borrow_mut();
            state.pair = apply_target_change(&state.pair, picked);
            push_target_history(&state.target_history, state.pair.target.as_ref())
        };
        self.render();
        let core = Arc::clone(&self.core);
        let app = Rc::clone(self);
        let patch = SettingsPatch {
            app: Some(AppSettingsPatch {
                target_history: Some(history.clone()),
                ..AppSettingsPatch::default()
            }),
            ..SettingsPatch::default()
        };
        self.state.borrow_mut().target_history = history;
        self.bridge.submit(
            async move { core.settings_update(&patch) },
            move |outcome| {
                if let Err(error) = outcome {
                    app.notify_failure(&format_error_message(&error).detail);
                }
                app.persist_selection();
                if schedule {
                    app.schedule_translate();
                }
            },
        );
    }

    pub(crate) fn finish_translate_success(
        self: &Rc<Self>,
        output: &TranslationOutput,
        target_language: &str,
    ) {
        self.state.borrow_mut().translate_loading = false;
        apply_success(&mut self.state.borrow_mut(), output);
        let history = history_request(&self.state.borrow(), target_language);
        let core = Arc::clone(&self.core);
        let app = Rc::clone(self);
        self.bridge
            .submit(async move { core.history_add(&history) }, move |outcome| {
                if let Err(error) = outcome {
                    app.notify_failure(&format_error_message(&error).detail);
                }
            });
        self.finish_auto_switch();
    }

    fn finish_auto_switch(self: &Rc<Self>) {
        let candidate = auto_switch_candidate(&self.state.borrow());
        if let Some(candidate) = candidate {
            self.state.borrow_mut().pair.target = Some(candidate);
            self.persist_selection();
            self.schedule_translate();
        }
        self.render();
    }

    pub(crate) fn finish_translate_error(self: &Rc<Self>, error: &CoreError) {
        self.state.borrow_mut().translate_loading = false;
        let formatted = format_error_message(error);
        apply_translate_error(
            &mut self.state.borrow_mut(),
            &formatted.short,
            &formatted.detail,
        );
        self.render();
    }

    pub fn do_swap(self: &Rc<Self>) {
        let swapped = {
            let mut state = self.state.borrow_mut();
            swap(&mut state)
        };
        if !swapped {
            return;
        }
        self.render();
        self.persist_selection();
        self.schedule_translate();
    }

    pub fn do_clear(self: &Rc<Self>) {
        self.cancel_debounce();
        self.core.translate_cancel();
        clear_input(&mut self.state.borrow_mut());
        self.render();
    }

    pub fn set_details_open(self: &Rc<Self>, open: bool) {
        if self.state.borrow().details_open == open {
            return;
        }
        self.state.borrow_mut().details_open = open;
        self.render();
    }

    pub fn do_copy_output(self: &Rc<Self>) {
        let text = self.state.borrow().translated_text.clone();
        copy_to_clipboard(&text);
        self.state.borrow_mut().copied_output = true;
        self.render();
        let app = Rc::clone(self);
        timeout_add_local_once(COPIED_DURATION, move || {
            app.state.borrow_mut().copied_output = false;
            app.render();
        });
    }

    pub fn do_copy_detail(self: &Rc<Self>) {
        let Some(detail) = self.state.borrow().status_detail.clone() else {
            return;
        };
        copy_to_clipboard(&detail);
        self.state.borrow_mut().copied_detail = true;
        self.render();
        let app = Rc::clone(self);
        timeout_add_local_once(COPIED_DURATION, move || {
            app.state.borrow_mut().copied_detail = false;
            app.render();
        });
    }

    pub fn persist_selection(self: &Rc<Self>) {
        let patch = selection_patch(&self.state.borrow());
        let core = Arc::clone(&self.core);
        let app = Rc::clone(self);
        self.bridge.submit(
            async move { core.settings_update(&patch) },
            move |outcome| {
                if let Err(error) = outcome {
                    app.notify_failure(&format_error_message(&error).detail);
                }
            },
        );
    }
}

fn selection_patch(state: &UiState) -> SettingsPatch {
    SettingsPatch {
        app: Some(AppSettingsPatch {
            active_provider: Some(ActiveProviderPatch {
                provider_id: clearable(state.active_provider_id.as_ref()),
                source_selection: Some(state.pair.source.clone()),
                target_language: clearable(state.pair.target.as_ref()),
            }),
            ..AppSettingsPatch::default()
        }),
        ..SettingsPatch::default()
    }
}

fn clearable(value: Option<&String>) -> ClearableText {
    match value {
        Some(text) => ClearableText::set(text),
        None => ClearableText::Clear,
    }
}

pub(crate) fn copy_to_clipboard(text: &str) {
    let Some(display) = gtk::gdk::Display::default() else {
        return;
    };
    display.clipboard().set_text(text);
}

#[cfg(test)]
mod tests {
    use crate::model::flow::swap;
    use crate::model::state::UiState;
    use opentranslate_core::types::translation::SourceLanguageSelection;
    use std::cell::RefCell;
    use std::panic::{self, AssertUnwindSafe};

    fn state_with_a_finished_translation() -> RefCell<UiState> {
        let mut state = UiState::initial();
        state.pair.source = SourceLanguageSelection::Explicit {
            code: "en".to_owned(),
        };
        state.pair.target = Some("de".to_owned());
        state.source_text = "Hello".to_owned();
        state.translated_text = "Hallo".to_owned();
        RefCell::new(state)
    }

    fn input_changed(state: &RefCell<UiState>, text: String) {
        if state.borrow().source_text == text {
            return;
        }
        state.borrow_mut().source_text = text;
    }

    #[test]
    fn swap_releases_the_borrow_before_the_text_view_sync_reenters_the_input_handler() {
        let state = state_with_a_finished_translation();
        let synced_text = {
            swap(&mut state.borrow_mut());
            state.borrow().source_text.clone()
        };
        let outcome = panic::catch_unwind(AssertUnwindSafe(|| {
            input_changed(&state, synced_text);
        }));
        assert!(outcome.is_ok());
        assert_eq!(state.borrow().source_text, "Hallo");
    }

    #[test]
    fn swap_holding_the_borrow_across_the_text_view_sync_panics_with_borrow_mut_error() {
        let state = state_with_a_finished_translation();
        let outcome = panic::catch_unwind(AssertUnwindSafe(|| {
            let mut guard = state.borrow_mut();
            swap(&mut guard);
            let text = guard.source_text.clone();
            input_changed(&state, text);
        }));
        assert!(outcome.is_err());
    }
}
