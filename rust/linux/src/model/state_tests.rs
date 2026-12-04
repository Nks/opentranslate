use super::{UiState, WorkspaceState};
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
fn empty_enabled_descriptors_show_the_empty_provider_state() {
    let mut state = UiState::initial();
    assert!(!state.has_configured_provider());
    state.descriptors = vec![descriptor("google")];
    assert!(!state.has_configured_provider());
    state.enabled_provider_ids = vec!["google".to_owned()];
    assert!(state.has_configured_provider());
}

#[test]
fn can_translate_needs_active_id_and_text_translation() {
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
fn provider_options_are_enabled_display_names() {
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
fn provider_display_name_resolves_only_among_enabled_providers() {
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
fn source_and_target_lists_filter_by_capability() {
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
fn swap_is_locked_while_source_is_auto() {
    let mut state = UiState::initial();
    assert_eq!(state.source_selection_code(), None);
    state.pair.source = SourceLanguageSelection::Explicit {
        code: "en".to_owned(),
    };
    assert_eq!(state.source_selection_code(), Some("en"));
}

#[test]
fn a_configured_provider_without_languages_shows_the_empty_catalog() {
    let mut state = UiState::initial();
    state.descriptors = vec![descriptor("google")];
    state.enabled_provider_ids = vec!["google".to_owned()];
    state.active_provider_id = Some("google".to_owned());
    state.capabilities = Some(capabilities(true));
    assert_eq!(state.workspace_state(), WorkspaceState::EmptyCatalog);
    state.languages = vec![Language {
        code: "en".to_owned(),
        name: "English".to_owned(),
        provider_code: "en".to_owned(),
        supports_source: true,
        supports_target: true,
    }];
    assert_eq!(state.workspace_state(), WorkspaceState::Editor);
}

#[test]
fn unconfigured_app_shows_the_configure_provider_page() {
    assert_eq!(
        UiState::initial().workspace_state(),
        WorkspaceState::ConfigureProvider
    );
}

#[test]
fn unavailable_reason_beats_the_empty_catalog_and_the_editor() {
    let mut state = UiState::initial();
    state.descriptors = vec![descriptor("google")];
    state.enabled_provider_ids = vec!["google".to_owned()];
    state.active_provider_id = Some("google".to_owned());
    state.provider_unavailable_reason = Some("google: Invalid API Key".to_owned());
    assert_eq!(state.workspace_state(), WorkspaceState::ProviderUnavailable);
    state.capabilities = Some(capabilities(true));
    assert_eq!(state.workspace_state(), WorkspaceState::ProviderUnavailable);
}

#[test]
fn an_unavailable_reason_without_a_configured_provider_still_asks_to_configure() {
    let mut state = UiState::initial();
    state.provider_unavailable_reason = Some("older switch error".to_owned());
    assert_eq!(state.workspace_state(), WorkspaceState::ConfigureProvider);
}

#[test]
fn settled_provider_with_no_languages_shows_the_empty_catalog() {
    let mut state = UiState::initial();
    assert!(!state.has_empty_catalog());
    state.active_provider_id = Some("google".to_owned());
    state.capabilities = Some(capabilities(true));
    assert!(state.has_empty_catalog());
    state.languages = vec![Language {
        code: "en".to_owned(),
        name: "English".to_owned(),
        provider_code: "en".to_owned(),
        supports_source: true,
        supports_target: true,
    }];
    assert!(!state.has_empty_catalog());
}

#[test]
fn loading_or_failed_switch_is_not_reported_as_an_empty_catalog() {
    let mut state = UiState::initial();
    state.active_provider_id = Some("google".to_owned());
    state.capabilities = Some(capabilities(true));
    state.provider_loading = true;
    assert!(!state.has_empty_catalog());
    state.provider_loading = false;
    state.capabilities = None;
    assert!(!state.has_empty_catalog());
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
