use opentranslate_core::types::translation::{SourceLanguageSelection, TranslationInput};

use crate::copy;

use super::pair::swap_pair;
use super::state::{UiState, WorkspaceState};

#[must_use]
pub fn is_blank(text: &str) -> bool {
    text.trim().is_empty()
}

#[must_use]
pub fn character_count(text: &str) -> usize {
    text.chars().count()
}

#[must_use]
pub fn input_placeholder(state: &UiState) -> &'static str {
    if state.provider_loading && state.pair.target.is_none() {
        return copy::LOADING_LANGUAGES_PLACEHOLDER;
    }
    if state.pair.target.is_none() {
        return copy::NO_TARGET_MESSAGE;
    }
    copy::SOURCE_PLACEHOLDER
}

#[must_use]
pub fn status_label_text(state: &UiState) -> &'static str {
    if state.workspace_state() == WorkspaceState::Editor
        && !is_blank(&state.source_text)
        && state.pair.target.is_none()
    {
        return copy::NO_TARGET_MESSAGE;
    }
    copy::READY_LABEL
}

pub fn prepare_translate_request(state: &mut UiState) -> Option<TranslationInput> {
    state.active_provider_id.as_ref()?;
    if is_blank(&state.source_text) {
        clear_output(state);
        return None;
    }
    let target_language = state.pair.target.clone()?;
    state.translate_loading = true;
    state.status_error = None;
    state.status_detail = None;
    Some(TranslationInput {
        text: state.source_text.clone(),
        source: state.pair.source.clone(),
        target_language,
        format: None,
    })
}

pub fn clear_output(state: &mut UiState) {
    state.translated_text = String::new();
    state.status_error = None;
    state.status_detail = None;
}

pub fn apply_translate_error(state: &mut UiState, short: &str, detail: &str) {
    state.status_error = Some(short.to_owned());
    state.status_detail = Some(detail.to_owned());
}

pub fn clear_input(state: &mut UiState) {
    state.source_text = String::new();
    clear_output(state);
    state.detected = None;
}

#[must_use]
pub fn needs_translate_after_switch(state: &UiState) -> bool {
    state.can_translate() && !is_blank(&state.source_text)
}

pub fn swap(state: &mut UiState) -> bool {
    if state.pair.source == SourceLanguageSelection::Auto {
        return false;
    }
    state.pair = swap_pair(&state.pair);
    if !state.translated_text.is_empty() {
        std::mem::swap(&mut state.source_text, &mut state.translated_text);
        state.translated_text = String::new();
    }
    true
}

#[cfg(test)]
#[path = "flow_tests.rs"]
mod tests;
