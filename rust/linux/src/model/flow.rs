use opentranslate_core::types::translation::{SourceLanguageSelection, TranslationInput};

use crate::copy;

use super::pair::swap_pair;
use super::state::UiState;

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
    if !state.can_translate() {
        return copy::PANE_DISABLED_PLACEHOLDER;
    }
    if state.pair.target.is_none() {
        return copy::NO_TARGET_PLACEHOLDER;
    }
    copy::SOURCE_PLACEHOLDER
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
mod tests {
    use super::{
        apply_translate_error, character_count, clear_input, input_placeholder, is_blank,
        needs_translate_after_switch, prepare_translate_request, swap,
    };
    use crate::copy;
    use crate::model::state::UiState;
    use opentranslate_core::types::translation::SourceLanguageSelection;

    fn explicit(code: &str) -> SourceLanguageSelection {
        SourceLanguageSelection::Explicit {
            code: code.to_owned(),
        }
    }

    fn text_capable(state: &mut UiState, provider: &str) {
        state.active_provider_id = Some(provider.to_owned());
        state.capabilities = Some(opentranslate_core::types::providers::ProviderCapabilities {
            text_translation: true,
            language_detection: true,
            supported_languages_discovery: true,
            document_translation: false,
        });
    }

    #[test]
    fn blank_input_sends_no_request_and_clears_output() {
        let mut state = UiState::initial();
        state.active_provider_id = Some("google".to_owned());
        state.translated_text = "stale".to_owned();
        state.source_text = "   ".to_owned();
        assert!(prepare_translate_request(&mut state).is_none());
        assert_eq!(state.translated_text, "");
        assert!(!state.translate_loading);
    }

    #[test]
    fn no_active_provider_skips_the_run() {
        let mut state = UiState::initial();
        state.source_text = "Hello".to_owned();
        assert!(prepare_translate_request(&mut state).is_none());
        assert!(!state.translate_loading);
    }

    #[test]
    fn request_carries_untrimmed_text_and_the_chosen_target() {
        let mut state = UiState::initial();
        text_capable(&mut state, "google");
        state.source_text = "  Hi  ".to_owned();
        state.pair.target = Some("fr".to_owned());
        let request = prepare_translate_request(&mut state).expect("a target was chosen");
        assert_eq!(request.text, "  Hi  ");
        assert_eq!(request.target_language, "fr");
        assert_eq!(request.source, SourceLanguageSelection::Auto);
        assert!(request.format.is_none());
        assert!(state.translate_loading);
    }

    #[test]
    fn no_target_sends_nothing_and_asks_for_a_target_in_the_placeholder() {
        let mut state = UiState::initial();
        text_capable(&mut state, "google");
        state.source_text = "Hello".to_owned();
        assert_eq!(input_placeholder(&state), copy::NO_TARGET_PLACEHOLDER);
        assert!(prepare_translate_request(&mut state).is_none());
        assert!(!state.translate_loading);
        state.pair.target = Some("de".to_owned());
        assert_eq!(input_placeholder(&state), copy::SOURCE_PLACEHOLDER);
        assert!(prepare_translate_request(&mut state).is_some());
    }

    #[test]
    fn placeholder_asks_for_provider_setup_until_the_provider_can_translate() {
        assert_eq!(
            input_placeholder(&UiState::initial()),
            copy::PANE_DISABLED_PLACEHOLDER
        );
    }

    #[test]
    fn failure_keeps_previous_output() {
        let mut state = UiState::initial();
        state.translated_text = "Hola".to_owned();
        apply_translate_error(
            &mut state,
            "Provider rate-limited the request. Wait a moment and retry.",
            "[rate_limited] raw",
        );
        assert_eq!(state.translated_text, "Hola");
        assert_eq!(
            state.status_error.as_deref(),
            Some("Provider rate-limited the request. Wait a moment and retry.")
        );
        assert_eq!(state.status_detail.as_deref(), Some("[rate_limited] raw"));
    }

    #[test]
    fn clear_input_resets_text_output_and_detection() {
        let mut state = UiState::initial();
        state.source_text = "Hello".to_owned();
        state.translated_text = "Hola".to_owned();
        state.detected = Some("es".to_owned());
        clear_input(&mut state);
        assert_eq!(state.source_text, "");
        assert_eq!(state.translated_text, "");
        assert_eq!(state.detected, None);
    }

    #[test]
    fn switch_schedules_only_with_can_translate_and_text() {
        let mut state = UiState::initial();
        state.source_text = "Hi".to_owned();
        assert!(!needs_translate_after_switch(&state));
        state.active_provider_id = Some("google".to_owned());
        state.capabilities = Some(opentranslate_core::types::providers::ProviderCapabilities {
            text_translation: true,
            language_detection: true,
            supported_languages_discovery: true,
            document_translation: false,
        });
        assert!(needs_translate_after_switch(&state));
        state.source_text = " ".to_owned();
        assert!(!needs_translate_after_switch(&state));
    }

    #[test]
    fn swap_moves_output_into_input() {
        let mut state = UiState::initial();
        state.pair.source = explicit("en");
        state.pair.target = Some("de".to_owned());
        state.source_text = "Hello".to_owned();
        state.translated_text = "Hallo".to_owned();
        assert!(swap(&mut state));
        assert_eq!(state.source_text, "Hallo");
        assert_eq!(state.translated_text, "");
        assert_eq!(state.pair.source, explicit("de"));
        assert_eq!(state.pair.target.as_deref(), Some("en"));
    }

    #[test]
    fn swap_on_auto_does_nothing() {
        let mut state = UiState::initial();
        state.source_text = "Hello".to_owned();
        state.translated_text = "Hallo".to_owned();
        assert!(!swap(&mut state));
        assert_eq!(state.source_text, "Hello");
        assert_eq!(state.translated_text, "Hallo");
    }

    #[test]
    fn blank_check_treats_whitespace_only_text_as_blank() {
        assert!(is_blank(" \n\t "));
        assert!(!is_blank(" x "));
    }

    #[test]
    fn counter_counts_unicode_scalars_in_untrimmed_text() {
        assert_eq!(character_count("Hello"), 5);
        assert_eq!(character_count("  Hi  "), 6);
        assert_eq!(character_count("\u{1F600}"), 1);
        assert_eq!(character_count("\u{1F600}\u{1F601}"), 2);
        assert_eq!(character_count("e\u{0301}"), 2);
    }
}
