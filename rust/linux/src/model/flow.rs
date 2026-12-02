use serde_json::json;

use opentranslate_core::types::translation::{SourceLanguageSelection, TranslationInput};

use super::pair::swap_pair;
use super::state::UiState;

#[must_use]
pub fn is_blank(text: &str) -> bool {
    text.trim().is_empty()
}

#[must_use]
pub fn character_count(text: &str) -> usize {
    text.encode_utf16().count()
}

#[must_use]
pub fn translate_input(state: &UiState) -> TranslationInput {
    TranslationInput {
        text: Some(json!(state.source_text)),
        source: Some(serde_json::to_value(&state.pair.source).unwrap_or(serde_json::Value::Null)),
        target_language: Some(json!(
            state.pair.target.clone().unwrap_or_else(|| "en".to_owned())
        )),
        format: None,
        timeout_ms: None,
    }
}

pub fn prepare_translate_request(state: &mut UiState) -> bool {
    if state.active_provider_id.is_none() {
        return false;
    }
    if is_blank(&state.source_text) {
        clear_output(state);
        return false;
    }
    state.translate_loading = true;
    state.status_error = None;
    state.status_detail = None;
    true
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwitchTranslatePolicy {
    TranslateWhenTextPresent,
    KeepExistingTranslation,
}

#[must_use]
pub fn schedules_after_switch(policy: SwitchTranslatePolicy, state: &UiState) -> bool {
    policy == SwitchTranslatePolicy::TranslateWhenTextPresent && needs_translate_after_switch(state)
}

#[must_use]
pub fn keeps_pending_debounce(policy: SwitchTranslatePolicy) -> bool {
    policy == SwitchTranslatePolicy::KeepExistingTranslation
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
        SwitchTranslatePolicy, apply_translate_error, clear_input, is_blank,
        keeps_pending_debounce, needs_translate_after_switch, prepare_translate_request,
        schedules_after_switch, swap, translate_input,
    };
    use crate::model::state::UiState;
    use opentranslate_core::types::translation::SourceLanguageSelection;
    use serde_json::{Value, json};

    fn explicit(code: &str) -> SourceLanguageSelection {
        SourceLanguageSelection::Explicit {
            code: code.to_owned(),
        }
    }

    fn text_value(value: Option<&Value>) -> String {
        value.and_then(Value::as_str).unwrap_or_default().to_owned()
    }

    #[test]
    fn blank_input_sends_no_request_and_clears_output_use_translation_34_42() {
        let mut state = UiState::initial();
        state.active_provider_id = Some("google".to_owned());
        state.translated_text = "stale".to_owned();
        state.source_text = "   ".to_owned();
        assert!(!prepare_translate_request(&mut state));
        assert_eq!(state.translated_text, "");
        assert!(!state.translate_loading);
    }

    #[test]
    fn no_active_provider_skips_the_run_use_translation_30_32() {
        let mut state = UiState::initial();
        state.source_text = "Hello".to_owned();
        assert!(!prepare_translate_request(&mut state));
        assert!(!state.translate_loading);
    }

    #[test]
    fn request_sends_untrimmed_text_with_target_fallback_en_use_translation_49_53() {
        let mut state = UiState::initial();
        state.active_provider_id = Some("google".to_owned());
        state.source_text = "  Hi  ".to_owned();
        assert!(prepare_translate_request(&mut state));
        let request = translate_input(&state);
        assert_eq!(text_value(request.text.as_ref()), "  Hi  ");
        assert_eq!(text_value(request.target_language.as_ref()), "en");
        state.pair.target = Some("fr".to_owned());
        assert_eq!(
            text_value(translate_input(&state).target_language.as_ref()),
            "fr"
        );
        assert_eq!(
            serde_json::to_value(&translate_input(&state).source).unwrap(),
            json!({ "mode": "auto" })
        );
    }

    #[test]
    fn failure_keeps_previous_output_use_translation_62_68() {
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
    fn clear_input_resets_text_output_and_detection_use_translation_139_146() {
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
    fn switch_schedules_only_with_can_translate_and_text_use_translation_197_202() {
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
    fn a_settings_reload_switch_keeps_the_existing_translation_while_a_user_switch_translates() {
        let mut state = UiState::initial();
        state.source_text = "Hi".to_owned();
        state.active_provider_id = Some("google".to_owned());
        state.capabilities = Some(opentranslate_core::types::providers::ProviderCapabilities {
            text_translation: true,
            language_detection: true,
            supported_languages_discovery: true,
            document_translation: false,
        });
        assert!(schedules_after_switch(
            SwitchTranslatePolicy::TranslateWhenTextPresent,
            &state
        ));
        assert!(!schedules_after_switch(
            SwitchTranslatePolicy::KeepExistingTranslation,
            &state
        ));
        state.source_text = String::new();
        assert!(!schedules_after_switch(
            SwitchTranslatePolicy::TranslateWhenTextPresent,
            &state
        ));
        assert!(keeps_pending_debounce(
            SwitchTranslatePolicy::KeepExistingTranslation
        ));
        assert!(!keeps_pending_debounce(
            SwitchTranslatePolicy::TranslateWhenTextPresent
        ));
    }

    #[test]
    fn swap_moves_output_into_input_index_vue_111_128() {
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
    fn swap_on_auto_does_nothing_index_vue_106_110() {
        let mut state = UiState::initial();
        state.source_text = "Hello".to_owned();
        state.translated_text = "Hallo".to_owned();
        assert!(!swap(&mut state));
        assert_eq!(state.source_text, "Hello");
        assert_eq!(state.translated_text, "Hallo");
    }

    #[test]
    fn blank_check_trims_like_javascript() {
        assert!(is_blank(" \n\t "));
        assert!(!is_blank(" x "));
    }

    #[test]
    fn counter_counts_untrimmed_utf16_units_translation_input_16() {
        assert_eq!(super::character_count("Hello"), 5);
        assert_eq!(super::character_count("  Hi  "), 6);
        assert_eq!(super::character_count("\u{1F600}"), 2);
    }
}
