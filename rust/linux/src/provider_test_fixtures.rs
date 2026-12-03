use crate::model::state::UiState;
use crate::provider_switch::{SaveEffect, save_effect, saved_switch_choice};
use crate::settings::SavedChange;
use opentranslate_core::types::languages::Language;
use opentranslate_core::types::providers::{ProviderCapabilities, ProviderDescriptorDto};
use opentranslate_core::types::settings::{
    ActiveProviderSelection, AppSettings, GoogleAuthMode, GoogleSettings, LibreSettings,
    ProvidersFile, SettingsSnapshot,
};
use opentranslate_core::types::translation::SourceLanguageSelection;

pub fn descriptor(id: &str) -> ProviderDescriptorDto {
    ProviderDescriptorDto {
        id: id.to_owned(),
        display_name: id.to_owned(),
        description: String::new(),
        settings_fields: Vec::new(),
        secret_fields: Vec::new(),
    }
}

pub fn selection(provider: Option<&str>, target: Option<&str>) -> ActiveProviderSelection {
    ActiveProviderSelection {
        provider_id: provider.map(str::to_owned),
        source_selection: SourceLanguageSelection::Auto,
        target_language: target.map(str::to_owned),
    }
}

pub fn snapshot(active: ActiveProviderSelection, providers: ProvidersFile) -> SettingsSnapshot {
    let app = AppSettings {
        active_provider: active,
        debounce_ms: 600,
        target_history: vec!["de".to_owned()],
        ..Default::default()
    };
    SettingsSnapshot { app, providers }
}

pub fn base_providers() -> ProvidersFile {
    ProvidersFile {
        google: GoogleSettings {
            enabled: true,
            auth_mode: GoogleAuthMode::ApiKey,
            ..GoogleSettings::default()
        },
        libretranslate: LibreSettings {
            enabled: true,
            endpoint: "https://a".to_owned(),
            ..LibreSettings::default()
        },
    }
}

pub fn disabled_providers() -> ProvidersFile {
    ProvidersFile {
        google: GoogleSettings {
            enabled: false,
            ..GoogleSettings::default()
        },
        libretranslate: LibreSettings {
            enabled: false,
            ..LibreSettings::default()
        },
    }
}

pub fn base_snapshot() -> SettingsSnapshot {
    snapshot(
        selection(Some("libretranslate"), Some("es")),
        base_providers(),
    )
}

pub fn empty_providers_snapshot() -> SettingsSnapshot {
    let mut saved = snapshot(selection(None, None), disabled_providers());
    saved.app.target_history.clear();
    saved
}

pub fn provider_ids(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|id| (*id).to_owned()).collect()
}

pub fn choice(counted: Option<&str>, enabled: &[&str], change: &SavedChange) -> Option<String> {
    saved_switch_choice(counted, &provider_ids(enabled), change)
}

pub fn effect(
    active: Option<&str>,
    in_flight: Option<&str>,
    enabled: &[&str],
    change: &SavedChange,
) -> SaveEffect {
    save_effect(active, in_flight, &provider_ids(enabled), change)
}

pub fn state_with_window_selection() -> UiState {
    let mut state = UiState::initial();
    state.descriptors = vec![descriptor("google"), descriptor("libretranslate")];
    state.enabled_provider_ids = vec!["google".to_owned()];
    state.active_provider_id = Some("google".to_owned());
    state.pair.source = SourceLanguageSelection::Explicit {
        code: "fr".to_owned(),
    };
    state.pair.target = Some("de".to_owned());
    state.target_history = vec!["ru".to_owned()];
    state.debounce_ms = 350.0;
    state
}

pub fn state_mid_switch() -> UiState {
    let mut state = state_with_window_selection();
    state.provider_loading = true;
    state.languages = vec![Language {
        code: "en".to_owned(),
        name: "English".to_owned(),
        provider_code: "en".to_owned(),
        supports_source: true,
        supports_target: true,
    }];
    state.capabilities = Some(ProviderCapabilities {
        text_translation: true,
        language_detection: true,
        supported_languages_discovery: true,
        document_translation: false,
    });
    state.banner_error = Some("older switch error".to_owned());
    state
}
