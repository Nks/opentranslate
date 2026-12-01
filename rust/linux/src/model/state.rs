use std::time::Duration;

use opentranslate_core::types::languages::Language;
use opentranslate_core::types::providers::{ProviderCapabilities, ProviderDescriptorDto};
use opentranslate_core::types::translation::SourceLanguageSelection;

use super::pair::LanguagePair;

#[derive(Clone, Debug)]
#[allow(clippy::struct_excessive_bools)]
pub struct UiState {
    pub descriptors: Vec<ProviderDescriptorDto>,
    pub enabled_provider_ids: Vec<String>,
    pub active_provider_id: Option<String>,
    pub languages: Vec<Language>,
    pub capabilities: Option<ProviderCapabilities>,
    pub pair: LanguagePair,
    pub target_history: Vec<String>,
    pub debounce_ms: f64,
    pub source_text: String,
    pub translated_text: String,
    pub detected: Option<String>,
    pub status_error: Option<String>,
    pub status_detail: Option<String>,
    pub banner_error: Option<String>,
    pub translate_loading: bool,
    pub provider_loading: bool,
    pub details_open: bool,
    pub copied_output: bool,
    pub copied_detail: bool,
}

impl UiState {
    #[must_use]
    pub fn initial() -> Self {
        Self {
            descriptors: Vec::new(),
            enabled_provider_ids: Vec::new(),
            active_provider_id: None,
            languages: Vec::new(),
            capabilities: None,
            pair: LanguagePair::auto(),
            target_history: Vec::new(),
            debounce_ms: 350.0,
            source_text: String::new(),
            translated_text: String::new(),
            detected: None,
            status_error: None,
            status_detail: None,
            banner_error: None,
            translate_loading: false,
            provider_loading: false,
            details_open: false,
            copied_output: false,
            copied_detail: false,
        }
    }

    #[must_use]
    pub fn active_descriptors(&self) -> Vec<&ProviderDescriptorDto> {
        self.descriptors
            .iter()
            .filter(|descriptor| self.enabled_provider_ids.contains(&descriptor.id))
            .collect()
    }

    #[must_use]
    pub fn has_configured_provider(&self) -> bool {
        !self.active_descriptors().is_empty()
    }

    #[must_use]
    pub fn can_translate(&self) -> bool {
        self.active_provider_id.is_some()
            && self
                .capabilities
                .as_ref()
                .is_some_and(|capabilities| capabilities.text_translation)
    }

    #[must_use]
    pub fn status_busy(&self) -> bool {
        self.translate_loading || self.provider_loading
    }

    #[must_use]
    pub fn provider_options(&self) -> Vec<(String, String)> {
        self.active_descriptors()
            .into_iter()
            .map(|descriptor| (descriptor.id.clone(), descriptor.display_name.clone()))
            .collect()
    }

    #[must_use]
    pub fn provider_display_name(&self) -> Option<&str> {
        self.active_provider_id.as_ref().and_then(|id| {
            self.active_descriptors()
                .into_iter()
                .find(|descriptor| &descriptor.id == id)
                .map(|descriptor| descriptor.display_name.as_str())
        })
    }

    #[must_use]
    pub fn source_languages(&self) -> Vec<Language> {
        self.languages
            .iter()
            .filter(|language| language.supports_source)
            .cloned()
            .collect()
    }

    #[must_use]
    pub fn target_languages(&self) -> Vec<Language> {
        self.languages
            .iter()
            .filter(|language| language.supports_target)
            .cloned()
            .collect()
    }

    #[must_use]
    pub fn language_name(&self, code: &str) -> Option<&str> {
        self.languages
            .iter()
            .find(|language| language.code == code)
            .map(|language| language.name.as_str())
    }

    #[must_use]
    pub fn source_selection_code(&self) -> Option<&str> {
        match &self.pair.source {
            SourceLanguageSelection::Auto => None,
            SourceLanguageSelection::Explicit { code } => Some(code.as_str()),
        }
    }

    #[must_use]
    pub fn debounce_duration(&self) -> Duration {
        if self.debounce_ms.is_finite() && self.debounce_ms >= 0.0 {
            Duration::from_secs_f64(self.debounce_ms.min(5000.0) / 1000.0)
        } else {
            Duration::from_millis(350)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::UiState;
    use opentranslate_core::types::languages::Language;
    use opentranslate_core::types::providers::{ProviderCapabilities, ProviderDescriptorDto};
    use opentranslate_core::types::translation::SourceLanguageSelection;

    fn descriptor(id: &str) -> ProviderDescriptorDto {
        ProviderDescriptorDto {
            id: id.to_owned(),
            display_name: format!("{id} display"),
            description: String::new(),
            settings_fields: Vec::new(),
            secret_fields: Vec::new(),
        }
    }

    fn capabilities(text: bool) -> ProviderCapabilities {
        ProviderCapabilities {
            text_translation: text,
            language_detection: true,
            supported_languages_discovery: true,
            document_translation: false,
        }
    }

    #[test]
    fn empty_enabled_descriptors_show_the_empty_provider_state_index_vue_83_85() {
        let mut state = UiState::initial();
        assert!(!state.has_configured_provider());
        state.descriptors = vec![descriptor("google")];
        assert!(!state.has_configured_provider());
        state.enabled_provider_ids = vec!["google".to_owned()];
        assert!(state.has_configured_provider());
    }

    #[test]
    fn can_translate_needs_active_id_and_text_translation_providers_ts_46_47() {
        let mut state = UiState::initial();
        state.descriptors = vec![descriptor("google")];
        state.enabled_provider_ids = vec!["google".to_owned()];
        assert!(!state.can_translate());
        state.active_provider_id = Some("google".to_owned());
        assert!(!state.can_translate());
        state.capabilities = Some(capabilities(false));
        assert!(!state.can_translate());
        state.capabilities = Some(capabilities(true));
        assert!(state.can_translate());
    }

    #[test]
    fn provider_options_are_enabled_display_names_index_vue_143() {
        let mut state = UiState::initial();
        state.descriptors = vec![descriptor("google"), descriptor("libretranslate")];
        state.enabled_provider_ids = vec!["libretranslate".to_owned()];
        assert_eq!(
            state.provider_options(),
            vec![(
                "libretranslate".to_owned(),
                "libretranslate display".to_owned()
            )]
        );
    }

    #[test]
    fn provider_display_name_resolves_only_among_enabled_providers_provider_selector_21_25() {
        let mut state = UiState::initial();
        state.descriptors = vec![descriptor("google"), descriptor("libretranslate")];
        state.active_provider_id = Some("libretranslate".to_owned());
        assert_eq!(state.provider_display_name(), None);
        state.enabled_provider_ids = vec!["libretranslate".to_owned()];
        assert_eq!(
            state.provider_display_name(),
            Some("libretranslate display")
        );
    }

    #[test]
    fn source_and_target_lists_filter_by_capability_providers_ts_40_41() {
        let mut state = UiState::initial();
        state.languages = vec![
            Language {
                code: "src".to_owned(),
                name: "Source Only".to_owned(),
                provider_code: "src".to_owned(),
                supports_source: true,
                supports_target: false,
            },
            Language {
                code: "tgt".to_owned(),
                name: "Target Only".to_owned(),
                provider_code: "tgt".to_owned(),
                supports_source: false,
                supports_target: true,
            },
        ];
        assert_eq!(state.source_languages().len(), 1);
        assert_eq!(state.target_languages()[0].code, "tgt");
    }

    #[test]
    fn swap_is_locked_while_source_is_auto_top_bar_vue_16_18() {
        let mut state = UiState::initial();
        assert_eq!(state.source_selection_code(), None);
        state.pair.source = SourceLanguageSelection::Explicit {
            code: "en".to_owned(),
        };
        assert_eq!(state.source_selection_code(), Some("en"));
    }

    #[test]
    fn debounce_reads_the_loaded_app_setting_with_default_fallback() {
        let mut state = UiState::initial();
        assert_eq!(state.debounce_duration().as_millis(), 350);
        state.debounce_ms = 600.0;
        assert_eq!(state.debounce_duration().as_millis(), 600);
        state.debounce_ms = f64::NAN;
        assert_eq!(state.debounce_duration().as_millis(), 350);
        state.debounce_ms = -1.0;
        assert_eq!(state.debounce_duration().as_millis(), 350);
        state.debounce_ms = f64::INFINITY;
        assert_eq!(state.debounce_duration().as_millis(), 350);
    }
}
