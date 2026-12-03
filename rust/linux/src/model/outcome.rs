use opentranslate_core::types::history::HistoryAddRequest;
use opentranslate_core::types::translation::{SourceLanguageSelection, TranslationOutput};

use super::reconcile::pick_fallback_target;
use super::state::UiState;

pub fn apply_success(state: &mut UiState, output: &TranslationOutput) {
    output
        .translated_text
        .clone_into(&mut state.translated_text);
    output
        .detected_source_language
        .clone_into(&mut state.detected);
}

#[must_use]
pub fn history_request(state: &UiState) -> HistoryAddRequest {
    let source_language_code = state.detected.clone().or_else(|| match &state.pair.source {
        SourceLanguageSelection::Explicit { code } => Some(code.clone()),
        SourceLanguageSelection::Auto => None,
    });
    HistoryAddRequest {
        source_text: state.source_text.clone(),
        translated_text: state.translated_text.clone(),
        source_language_code: source_language_code.unwrap_or_else(|| "auto".to_owned()),
        target_language_code: state.pair.target.clone().unwrap_or_else(|| "en".to_owned()),
        provider: state
            .active_provider_id
            .clone()
            .unwrap_or_else(|| "unknown".to_owned()),
    }
}

#[must_use]
pub fn auto_switch_candidate(state: &UiState) -> Option<String> {
    let detected = state.detected.as_ref()?;
    if state.pair.source != SourceLanguageSelection::Auto {
        return None;
    }
    let target = state.pair.target.as_ref()?;
    if detected != target {
        return None;
    }
    pick_fallback_target(&state.target_history, detected, Some(target))
}

#[cfg(test)]
mod tests {
    use super::{apply_success, auto_switch_candidate, history_request};
    use crate::model::state::UiState;
    use opentranslate_core::types::translation::{SourceLanguageSelection, TranslationOutput};

    fn explicit(code: &str) -> SourceLanguageSelection {
        SourceLanguageSelection::Explicit {
            code: code.to_owned(),
        }
    }

    #[test]
    fn success_overwrites_output_and_detected_language_use_translation_55_57() {
        let mut state = UiState::initial();
        state.translated_text = "old".to_owned();
        apply_success(
            &mut state,
            &TranslationOutput {
                translated_text: "Hola".to_owned(),
                detected_source_language: Some("es".to_owned()),
                provider: "libretranslate".to_owned(),
                raw_metadata: None,
            },
        );
        assert_eq!(state.translated_text, "Hola");
        assert_eq!(state.detected.as_deref(), Some("es"));
    }

    #[test]
    fn history_payload_falls_back_through_detected_explicit_auto_use_translation_105_120() {
        let mut state = UiState::initial();
        state.source_text = "Hello".to_owned();
        state.translated_text = "Hola".to_owned();
        let entry = history_request(&state);
        assert_eq!(entry.source_language_code, "auto");
        assert_eq!(entry.target_language_code, "en");
        assert_eq!(entry.provider, "unknown");
        state.pair.source = explicit("en");
        let entry = history_request(&state);
        assert_eq!(entry.source_language_code, "en");
        state.detected = Some("es".to_owned());
        state.pair.target = Some("fr".to_owned());
        state.active_provider_id = Some("libretranslate".to_owned());
        let entry = history_request(&state);
        assert_eq!(entry.source_language_code, "es");
        assert_eq!(entry.target_language_code, "fr");
        assert_eq!(entry.provider, "libretranslate");
        assert_eq!(entry.source_text, "Hello");
    }

    #[test]
    fn auto_switch_fires_only_on_detected_equal_target_from_history_use_translation_71_103() {
        let mut state = UiState::initial();
        state.detected = Some("de".to_owned());
        state.pair.target = Some("de".to_owned());
        assert_eq!(auto_switch_candidate(&state), None);
        state.target_history = vec!["es".to_owned(), "fr".to_owned()];
        assert_eq!(auto_switch_candidate(&state).as_deref(), Some("es"));
        state.pair.source = explicit("de");
        assert_eq!(auto_switch_candidate(&state), None);
        state.pair.source = SourceLanguageSelection::Auto;
        state.detected = Some("en".to_owned());
        assert_eq!(auto_switch_candidate(&state), None);
    }

    #[test]
    fn auto_switch_without_history_candidate_leaves_target_null_equivalent() {
        let mut state = UiState::initial();
        state.detected = Some("de".to_owned());
        state.pair.target = Some("de".to_owned());
        state.target_history = vec!["de".to_owned()];
        assert_eq!(auto_switch_candidate(&state), None);
    }
}
