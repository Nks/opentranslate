use crate::model::state::UiState;
use crate::provider_switch::{SaveEffect, save_effect, saved_switch_choice};
use crate::settings::SavedChange;
use opentranslate_core::types::languages::Language;
use opentranslate_core::types::providers::{ProviderCapabilities, ProviderDescriptorDto};
use opentranslate_core::types::settings::{ActiveProviderSelection, AppSettings, SettingsSnapshot};
use opentranslate_core::types::translation::SourceLanguageSelection;
use serde_json::{Map, Value, json};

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
        unknown: Map::new(),
    }
}

pub fn snapshot(active: ActiveProviderSelection, providers: Value) -> SettingsSnapshot {
    let app = AppSettings {
        active_provider: active,
        debounce_ms: 600,
        target_history: vec!["de".to_owned()],
        ..Default::default()
    };
    let Value::Object(providers) = providers else {
        panic!("providers object");
    };
    SettingsSnapshot { app, providers }
}

pub fn base_snapshot() -> SettingsSnapshot {
    snapshot(
        selection(Some("libretranslate"), Some("es")),
        json!({
            "google": { "enabled": true, "authMode": "api-key" },
            "libretranslate": { "enabled": true, "endpoint": "https://a" }
        }),
    )
}

pub fn provider(enabled: Value, extra: Value) -> Value {
    let Value::Object(mut map) = extra else {
        panic!("slice object");
    };
    map.insert("enabled".to_owned(), enabled);
    Value::Object(map)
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

pub fn empty_providers_snapshot() -> SettingsSnapshot {
    let mut saved = snapshot(
        selection(None, None),
        json!({
            "google": { "enabled": false },
            "libretranslate": { "enabled": false }
        }),
    );
    saved.app.target_history.clear();
    saved
}
