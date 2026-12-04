use gtk::prelude::*;
use gtk::{Button, TextView};

use crate::a11y::set_named_button_text;
use crate::copy;
use crate::model::controls::{self, CopyButton};
use crate::model::flow::{character_count, input_placeholder, status_label_text};
use crate::model::language_rows::{AUTO_PAYLOAD, PickRow, language_rows};
use crate::model::state::{UiState, WorkspaceState};
use crate::picker::Picker;
use crate::widgets::TranslatorWidgets;

#[must_use]
pub fn text_view_content(view: &TextView) -> String {
    let buffer = view.buffer();
    buffer
        .text(&buffer.start_iter(), &buffer.end_iter(), false)
        .to_string()
}

pub fn set_text_view(view: &TextView, text: &str) {
    if text_view_content(view) != text {
        view.buffer().set_text(text);
    }
}

pub fn render_all(w: &TranslatorWidgets, state: &UiState) {
    render_header(w, state);
    render_workspace(w, state);
    render_input(w, state);
    render_output(w, state);
    render_banner(w, state);
    render_status(w, state);
}

fn render_workspace(w: &TranslatorWidgets, state: &UiState) {
    let workspace = state.workspace_state();
    let editor = workspace == WorkspaceState::Editor;
    let configure = workspace == WorkspaceState::ConfigureProvider;
    let catalog_empty = workspace == WorkspaceState::EmptyCatalog;
    let unavailable = workspace == WorkspaceState::ProviderUnavailable;
    w.panes.set_visible(editor);
    w.empty.container.set_visible(configure);
    w.empty_catalog.container.set_visible(catalog_empty);
    w.unavailable.container.set_visible(unavailable);
    w.unavailable
        .container
        .set_description(state.provider_unavailable_reason.as_deref());
}

fn render_header(w: &TranslatorWidgets, state: &UiState) {
    render_picker_header(
        &PickerHeader {
            provider: &w.header.provider,
            source: &w.header.source,
            target: &w.header.target,
        },
        state,
    );
    w.header
        .swap
        .set_sensitive(state.source_selection_code().is_some());
}

pub(crate) struct PickerHeader<'a> {
    pub provider: &'a Picker,
    pub source: &'a Picker,
    pub target: &'a Picker,
}

pub(crate) fn render_picker_header(header: &PickerHeader<'_>, state: &UiState) {
    let provider_rows: Vec<PickRow> = state
        .provider_options()
        .into_iter()
        .map(|(id, display_name)| PickRow {
            label: display_name,
            payload: id,
        })
        .collect();
    header.provider.set_rows(provider_rows);
    header
        .provider
        .set_selected_payload(state.active_provider_id.clone());
    header.provider.set_text(
        state
            .provider_display_name()
            .unwrap_or(copy::PROVIDER_PLACEHOLDER),
    );

    let source_languages = state.source_languages();
    let source_empty = source_languages.is_empty();
    header
        .source
        .set_rows(language_rows(&source_languages, true));
    header
        .source
        .set_selected_payload(Some(source_selected_payload(state)));
    header.source.set_text(if source_empty {
        copy::NO_LANGUAGES_PLACEHOLDER
    } else {
        state
            .source_selection_code()
            .and_then(|code| state.language_name(code))
            .unwrap_or(copy::AUTO_DETECT_LABEL)
    });
    header.source.set_enabled(
        !source_empty,
        source_empty.then_some(copy::NO_LANGUAGES_REASON),
    );

    let target_languages = state.target_languages();
    let target_empty = target_languages.is_empty();
    header
        .target
        .set_rows(language_rows(&target_languages, false));
    header
        .target
        .set_selected_payload(state.pair.target.clone());
    header.target.set_text(if target_empty {
        copy::NO_LANGUAGES_PLACEHOLDER
    } else {
        state
            .pair
            .target
            .as_ref()
            .and_then(|code| state.language_name(code))
            .unwrap_or(copy::TARGET_PLACEHOLDER)
    });
    header.target.set_enabled(
        !target_empty,
        target_empty.then_some(copy::NO_LANGUAGES_REASON),
    );
}

pub(crate) fn show_button_pair(hidden: &Button, shown: &Button, shown_visible: bool) {
    let move_focus = hidden.has_focus();
    hidden.set_visible(false);
    shown.set_visible(shown_visible);
    if shown_visible && move_focus {
        shown.grab_focus();
    }
}

fn source_selected_payload(state: &UiState) -> String {
    state
        .source_selection_code()
        .map_or_else(|| AUTO_PAYLOAD.to_owned(), str::to_owned)
}

fn render_input(w: &TranslatorWidgets, state: &UiState) {
    let disabled = !state.can_translate();
    w.input.view.set_editable(!disabled);
    set_text_view(&w.input.view, &state.source_text);
    w.input.placeholder.set_label(input_placeholder(state));
    w.input
        .placeholder
        .set_visible(state.source_text.is_empty());
    w.input
        .char_count
        .set_label(&copy::characters_label(character_count(&state.source_text)));
    w.input
        .clear
        .set_visible(!state.source_text.is_empty() && !disabled);
}

fn render_output(w: &TranslatorWidgets, state: &UiState) {
    set_text_view(&w.output.view, &state.translated_text);
    w.output.spinner.set_visible(state.translate_loading);
    w.output.spinner.set_spinning(state.translate_loading);
    w.output
        .provider_badge
        .set_label(state.active_provider_id.as_deref().unwrap_or(""));
    w.output
        .provider_badge
        .set_visible(state.active_provider_id.is_some());
    let copy_shown = controls::copy_button_shown(state);
    let (hidden, shown) = match controls::copy_button_active(state) {
        CopyButton::Normal => (&w.output.copied, &w.output.copy),
        CopyButton::Copied => (&w.output.copy, &w.output.copied),
    };
    show_button_pair(hidden, shown, copy_shown);
}

fn render_banner(w: &TranslatorWidgets, state: &UiState) {
    let page_shows_the_reason = state.workspace_state() == WorkspaceState::ProviderUnavailable;
    w.banner
        .container
        .set_visible(state.banner_error.is_some() && !page_shows_the_reason);
    w.banner
        .text
        .set_label(state.banner_error.as_deref().unwrap_or(""));
}

fn render_status(w: &TranslatorWidgets, state: &UiState) {
    let busy = state.status_busy();
    w.status.spinner.set_visible(busy);
    w.status.spinner.set_spinning(busy);
    let has_error = state.status_error.is_some();
    w.status
        .error
        .set_label(state.status_error.as_deref().unwrap_or(""));
    w.status.error.set_visible(has_error);
    w.status
        .details
        .set_visible(controls::details_toggle_shown(state));
    w.status.details.set_expanded(state.details_open);
    w.status.retry.set_visible(has_error);
    w.status.ready.set_label(status_label_text(state));
    w.status.ready.set_visible(!busy && !has_error);
    w.status
        .detail
        .set_label(state.status_detail.as_deref().unwrap_or(""));
    set_named_button_text(
        &w.status.copy_detail,
        if state.copied_detail {
            copy::COPIED_LABEL
        } else {
            copy::COPY_LABEL
        },
    );
}

#[cfg(test)]
mod text_sync_tests {
    use crate::model::state::UiState;
    use std::cell::{Cell, RefCell};

    struct FakeBuffer {
        contents: String,
    }

    impl FakeBuffer {
        fn set_text(&mut self, text: &str, mut on_changed: impl FnMut(&str)) {
            if self.contents == text {
                return;
            }
            self.contents.clear();
            on_changed("");
            self.contents.push_str(text);
            on_changed(text);
        }
    }

    fn changed_handler(
        state: &RefCell<UiState>,
        syncing: &Cell<bool>,
        reentries: &Cell<usize>,
    ) -> impl FnMut(&str) {
        move |text: &str| {
            if syncing.get() {
                return;
            }
            reentries.set(reentries.get() + 1);
            state.borrow_mut().source_text = text.to_owned();
        }
    }

    #[test]
    fn programmatic_text_sync_leaves_the_changed_handler_disarmed() {
        let state = RefCell::new(UiState::initial());
        state.borrow_mut().source_text = "Hallo".to_owned();
        let syncing = Cell::new(true);
        let reentries = Cell::new(0_usize);
        let mut buffer = FakeBuffer {
            contents: "Hello".to_owned(),
        };
        buffer.set_text("Hallo", changed_handler(&state, &syncing, &reentries));
        assert_eq!(reentries.get(), 0);
        assert_eq!(buffer.contents, "Hallo");
        assert_eq!(state.borrow().source_text, "Hallo");
    }

    #[test]
    fn unguarded_set_text_over_existing_content_fires_the_handler_twice() {
        let state = RefCell::new(UiState::initial());
        state.borrow_mut().source_text = "Hallo".to_owned();
        let syncing = Cell::new(false);
        let reentries = Cell::new(0_usize);
        let mut buffer = FakeBuffer {
            contents: "Hello".to_owned(),
        };
        buffer.set_text("Hallo", changed_handler(&state, &syncing, &reentries));
        assert_eq!(reentries.get(), 2);
    }

    #[test]
    fn typed_text_with_the_guard_down_still_updates_source_text() {
        let state = RefCell::new(UiState::initial());
        let syncing = Cell::new(false);
        let reentries = Cell::new(0_usize);
        changed_handler(&state, &syncing, &reentries)("Hola");
        assert_eq!(reentries.get(), 1);
        assert_eq!(state.borrow().source_text, "Hola");
    }
}
