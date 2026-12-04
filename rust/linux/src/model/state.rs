use std::time::Duration;

use opentranslate_core::types::languages::Language;
use opentranslate_core::types::providers::{ProviderCapabilities, ProviderDescriptorDto};
use opentranslate_core::types::translation::SourceLanguageSelection;

use super::pair::LanguagePair;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkspaceState {
    ProviderUnavailable,
    EmptyCatalog,
    Editor,
    ConfigureProvider,
}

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
    pub provider_unavailable_reason: Option<String>,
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
            provider_unavailable_reason: None,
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
    pub fn has_empty_catalog(&self) -> bool {
        self.active_provider_id.is_some()
            && self.capabilities.is_some()
            && !self.provider_loading
            && self.languages.is_empty()
    }

    #[must_use]
    pub fn workspace_state(&self) -> WorkspaceState {
        if self.provider_unavailable_reason.is_some() && self.has_configured_provider() {
            return WorkspaceState::ProviderUnavailable;
        }
        if self.has_empty_catalog() {
            return WorkspaceState::EmptyCatalog;
        }
        if self.has_configured_provider() {
            return WorkspaceState::Editor;
        }
        WorkspaceState::ConfigureProvider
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
#[path = "state_tests.rs"]
mod tests;
