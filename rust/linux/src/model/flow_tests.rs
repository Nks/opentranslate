use super::{
    apply_translate_error, character_count, clear_input, input_placeholder, is_blank,
    needs_translate_after_switch, prepare_translate_request, status_label_text, swap,
};
use crate::copy;
use crate::model::state::UiState;
use opentranslate_core::types::providers::ProviderDescriptorDto;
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

fn configured(state: &mut UiState, provider: &str) {
    state.descriptors = vec![ProviderDescriptorDto {
        id: provider.to_owned(),
        display_name: format!("{provider} display"),
        description: String::new(),
        settings_fields: Vec::new(),
        secret_fields: Vec::new(),
    }];
    state.enabled_provider_ids = vec![provider.to_owned()];
}

fn editor_state(provider: &str) -> UiState {
    let mut state = UiState::initial();
    configured(&mut state, provider);
    text_capable(&mut state, provider);
    state.languages = vec![opentranslate_core::types::languages::Language {
        code: "en".to_owned(),
        name: "English".to_owned(),
        provider_code: "en".to_owned(),
        supports_source: true,
        supports_target: true,
    }];
    state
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
    assert_eq!(input_placeholder(&state), copy::NO_TARGET_MESSAGE);
    assert!(prepare_translate_request(&mut state).is_none());
    assert!(!state.translate_loading);
    state.pair.target = Some("de".to_owned());
    assert_eq!(input_placeholder(&state), copy::SOURCE_PLACEHOLDER);
    assert!(prepare_translate_request(&mut state).is_some());
}

#[test]
fn placeholder_names_loading_only_while_a_switch_is_settling() {
    let mut state = editor_state("libretranslate");
    state.provider_loading = true;
    assert_eq!(
        input_placeholder(&state),
        copy::LOADING_LANGUAGES_PLACEHOLDER
    );
    state.pair.target = Some("de".to_owned());
    assert_eq!(input_placeholder(&state), copy::SOURCE_PLACEHOLDER);
    state.pair.target = None;
    state.provider_loading = false;
    assert_eq!(input_placeholder(&state), copy::NO_TARGET_MESSAGE);
}

#[test]
fn status_line_asks_for_a_target_while_typed_text_waits_without_one() {
    let mut state = editor_state("libretranslate");
    assert_eq!(status_label_text(&state), copy::READY_LABEL);
    state.source_text = "Hello".to_owned();
    assert_eq!(status_label_text(&state), copy::NO_TARGET_MESSAGE);
    state.pair.target = Some("de".to_owned());
    assert_eq!(status_label_text(&state), copy::READY_LABEL);
}

#[test]
fn status_line_stays_ready_while_a_page_replaces_the_editor() {
    let mut state = editor_state("google");
    state.source_text = "Hello".to_owned();
    state.provider_unavailable_reason = Some("google: Invalid API Key".to_owned());
    assert_eq!(status_label_text(&state), copy::READY_LABEL);
    state.provider_unavailable_reason = None;
    state.languages = Vec::new();
    state.pair.target = None;
    assert_eq!(status_label_text(&state), copy::READY_LABEL);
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
