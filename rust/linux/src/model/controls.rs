use super::state::UiState;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopyButton {
    Normal,
    Copied,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetailsToggle {
    Show,
    Hide,
}

#[must_use]
pub fn copy_button_shown(state: &UiState) -> bool {
    !state.translated_text.is_empty() && state.can_translate()
}

#[must_use]
pub fn copy_button_active(state: &UiState) -> CopyButton {
    if state.copied_output {
        CopyButton::Copied
    } else {
        CopyButton::Normal
    }
}

#[must_use]
pub fn details_toggle_shown(state: &UiState) -> bool {
    state.status_error.is_some() && state.status_detail.is_some()
}

#[must_use]
pub fn details_toggle_active(state: &UiState) -> DetailsToggle {
    if state.details_open {
        DetailsToggle::Hide
    } else {
        DetailsToggle::Show
    }
}

#[cfg(test)]
mod tests {
    use super::{
        CopyButton, DetailsToggle, copy_button_active, copy_button_shown, details_toggle_active,
        details_toggle_shown,
    };
    use crate::model::state::UiState;
    use opentranslate_core::types::providers::ProviderCapabilities;

    fn text_capable_state() -> UiState {
        let mut state = UiState::initial();
        state.active_provider_id = Some("google".to_owned());
        state.capabilities = Some(ProviderCapabilities {
            text_translation: true,
            language_detection: true,
            supported_languages_discovery: true,
            document_translation: false,
        });
        state
    }

    #[test]
    fn copied_output_state_shows_the_copied_button_translation_output_71() {
        assert_eq!(copy_button_active(&UiState::initial()), CopyButton::Normal);
        let mut state = UiState::initial();
        state.copied_output = true;
        assert_eq!(copy_button_active(&state), CopyButton::Copied);
    }

    #[test]
    fn copy_button_shown_needs_translation_and_can_translate_translation_output_67() {
        assert!(!copy_button_shown(&UiState::initial()));
        let mut state = text_capable_state();
        assert!(!copy_button_shown(&state));
        state.translated_text = "Hola".to_owned();
        assert!(copy_button_shown(&state));
        state.translated_text.clear();
        assert!(!copy_button_shown(&state));
    }

    #[test]
    fn details_open_state_shows_the_hide_button_status_bar_51() {
        assert_eq!(
            details_toggle_active(&UiState::initial()),
            DetailsToggle::Show
        );
        let mut state = UiState::initial();
        state.details_open = true;
        assert_eq!(details_toggle_active(&state), DetailsToggle::Hide);
    }

    #[test]
    fn details_toggle_shown_needs_error_and_detail_status_bar_47() {
        let mut state = UiState::initial();
        assert!(!details_toggle_shown(&state));
        state.status_error = Some("boom".to_owned());
        assert!(!details_toggle_shown(&state));
        state.status_detail = Some("detail".to_owned());
        assert!(details_toggle_shown(&state));
    }
}
