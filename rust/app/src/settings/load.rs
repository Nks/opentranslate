use serde_json::{Map, Value};

use crate::settings::accelerator::{SettingsPlatform, validate_quick_translate_shortcut};
use crate::settings::defaults::{CURRENT_SCHEMA_VERSION, MAX_DEBOUNCE_MS, TARGET_HISTORY_MAX};
use crate::settings::fields;
use crate::types::settings::{
    ActiveProviderSelection, AdvancedSettings, AppSettings, GoogleSettings, LibreSettings,
    ProvidersFile, SettingsFile, ShortcutsSettings,
};
use crate::types::translation::SourceLanguageSelection;

pub(crate) fn parse_root(raw: &[u8]) -> Option<Map<String, Value>> {
    match serde_json::from_slice::<Value>(raw) {
        Ok(Value::Object(root)) => (object_or_absent(root.get("app"))
            && object_or_absent(root.get("providers")))
        .then_some(root),
        _ => None,
    }
}

fn object_or_absent(value: Option<&Value>) -> bool {
    value.is_none_or(Value::is_object)
}

pub(crate) fn raw_schema_version(root: &Map<String, Value>) -> Option<f64> {
    root.get("schemaVersion").and_then(Value::as_f64)
}

pub(crate) fn newer_schema_version(root: &Map<String, Value>) -> Option<f64> {
    raw_schema_version(root).filter(|version| *version > f64::from(CURRENT_SCHEMA_VERSION))
}

pub(crate) fn file_from_root(
    root: &Map<String, Value>,
    platform: SettingsPlatform,
) -> SettingsFile {
    SettingsFile {
        schema_version: whole_number(root.get("schemaVersion"))
            .filter(|whole| *whole >= u64::from(CURRENT_SCHEMA_VERSION))
            .unwrap_or(u64::from(CURRENT_SCHEMA_VERSION)),
        app: app_from_value(root.get("app"), platform),
        providers: providers_from_value(root.get("providers")),
    }
}

fn app_from_value(value: Option<&Value>, platform: SettingsPlatform) -> AppSettings {
    let Some(app) = value.and_then(legacy_active_provider) else {
        return AppSettings::default();
    };
    let default = AppSettings::default();
    AppSettings {
        launch_at_startup: bool_field(&app, "launchAtStartup", default.launch_at_startup),
        theme: fields::typed_value(&app, "theme").unwrap_or(default.theme),
        default_target_language: optional_text(
            &app,
            "defaultTargetLanguage",
            default.default_target_language,
        ),
        debounce_ms: debounce_field(&app, default.debounce_ms),
        history_enabled: bool_field(&app, "historyEnabled", default.history_enabled),
        history_retention_mode: fields::typed_value(&app, "historyRetentionMode")
            .unwrap_or(default.history_retention_mode),
        show_tray: bool_field(&app, "showTray", default.show_tray),
        close_behavior: fields::typed_value(&app, "closeBehavior")
            .unwrap_or(default.close_behavior),
        shortcuts: shortcuts_from_value(app.get("shortcuts"), platform),
        advanced: advanced_from_value(app.get("advanced")),
        active_provider: active_provider_from_value(app.get("activeProvider")),
        target_history: target_history_codes(app.get("targetHistory")),
        unknown: Map::new(),
    }
}

fn legacy_active_provider(value: &Value) -> Option<Map<String, Value>> {
    let mut app = value.as_object()?.clone();
    if let Some(Value::String(provider_id)) = app.get("activeProvider") {
        app.insert(
            "activeProvider".to_owned(),
            serde_json::json!({
                "providerId": provider_id,
                "sourceSelection": { "mode": "auto" },
                "targetLanguage": null
            }),
        );
    }
    Some(app)
}

fn shortcuts_from_value(value: Option<&Value>, platform: SettingsPlatform) -> ShortcutsSettings {
    let Some(map) = value.and_then(Value::as_object) else {
        return ShortcutsSettings::default();
    };
    let default = ShortcutsSettings::default();
    ShortcutsSettings {
        quick_translate: quick_translate_field(map, &default.quick_translate, platform),
        open_main: non_empty_string_field(map, "openMain", default.open_main),
        quick_translate_enabled: bool_field(
            map,
            "quickTranslateEnabled",
            default.quick_translate_enabled,
        ),
        unknown: Map::new(),
    }
}

fn quick_translate_field(
    map: &Map<String, Value>,
    fallback: &str,
    platform: SettingsPlatform,
) -> String {
    map.get("quickTranslate")
        .and_then(Value::as_str)
        .filter(|text| !text.is_empty())
        .filter(|text| validate_quick_translate_shortcut(text, platform).is_empty())
        .map_or_else(|| fallback.to_owned(), str::to_owned)
}

fn non_empty_string_field(map: &Map<String, Value>, key: &'static str, fallback: String) -> String {
    fields::non_empty_string_field(map, key)
        .ok()
        .flatten()
        .unwrap_or(fallback)
}

fn advanced_from_value(value: Option<&Value>) -> AdvancedSettings {
    let Some(map) = value.and_then(Value::as_object) else {
        return AdvancedSettings::default();
    };
    AdvancedSettings {
        request_timeout_ms: timeout_field(map, AdvancedSettings::default().request_timeout_ms),
        unknown: Map::new(),
    }
}

fn active_provider_from_value(value: Option<&Value>) -> ActiveProviderSelection {
    let Some(map) = value.and_then(Value::as_object) else {
        return ActiveProviderSelection::default();
    };
    let default = ActiveProviderSelection::default();
    ActiveProviderSelection {
        provider_id: optional_text(map, "providerId", default.provider_id),
        source_selection: source_selection_field(map, default.source_selection),
        target_language: optional_text(map, "targetLanguage", default.target_language),
        unknown: Map::new(),
    }
}

fn source_selection_field(
    map: &Map<String, Value>,
    fallback: SourceLanguageSelection,
) -> SourceLanguageSelection {
    match fields::typed_value::<SourceLanguageSelection>(map, "sourceSelection") {
        Some(SourceLanguageSelection::Explicit { code }) if code.is_empty() => fallback,
        Some(selection) => selection,
        None => fallback,
    }
}

fn providers_from_value(value: Option<&Value>) -> ProvidersFile {
    let Some(map) = value.and_then(Value::as_object) else {
        return ProvidersFile::default();
    };
    ProvidersFile {
        google: google_from_value(map.get("google")),
        libretranslate: libre_from_value(map.get("libretranslate")),
    }
}

fn google_from_value(value: Option<&Value>) -> GoogleSettings {
    let Some(map) = value.and_then(Value::as_object) else {
        return GoogleSettings::default();
    };
    let default = GoogleSettings::default();
    GoogleSettings {
        enabled: bool_field(map, "enabled", default.enabled),
        auth_mode: fields::typed_value(map, "authMode").unwrap_or(default.auth_mode),
        project_id: string_field(map, "projectId", default.project_id),
        credentials_json_path: string_field(
            map,
            "credentialsJsonPath",
            default.credentials_json_path,
        ),
        api_key: optional_text(map, "apiKey", default.api_key),
        edition: fields::typed_value(map, "edition").unwrap_or(default.edition),
        location: optional_string_field(map, "location", default.location),
        request_timeout_ms: timeout_field(map, default.request_timeout_ms),
    }
}

fn libre_from_value(value: Option<&Value>) -> LibreSettings {
    let Some(map) = value.and_then(Value::as_object) else {
        return LibreSettings::default();
    };
    let default = LibreSettings::default();
    let saved_endpoint = map.get("endpoint");
    let malformed_endpoint = saved_endpoint.is_some_and(|value| !value.is_string());
    let endpoint = match saved_endpoint {
        Some(Value::String(text)) => text.trim().to_owned(),
        _ => default.endpoint,
    };
    LibreSettings {
        enabled: bool_field(map, "enabled", default.enabled) && !malformed_endpoint,
        endpoint,
        api_key: optional_text(map, "apiKey", default.api_key),
        request_timeout_ms: timeout_field(map, default.request_timeout_ms),
        allow_self_signed_tls: bool_field(map, "allowSelfSignedTls", default.allow_self_signed_tls),
    }
}

fn bool_field(map: &Map<String, Value>, key: &'static str, fallback: bool) -> bool {
    fields::bool_field(map, key)
        .ok()
        .flatten()
        .unwrap_or(fallback)
}

fn string_field(map: &Map<String, Value>, key: &'static str, fallback: String) -> String {
    fields::any_string_field(map, key)
        .ok()
        .flatten()
        .unwrap_or(fallback)
}

fn optional_text(
    map: &Map<String, Value>,
    key: &'static str,
    fallback: Option<String>,
) -> Option<String> {
    fields::optional_text(map, key)
        .ok()
        .flatten()
        .and_then(|field| field.0)
        .or(fallback)
}

fn optional_string_field(
    map: &Map<String, Value>,
    key: &'static str,
    fallback: Option<String>,
) -> Option<String> {
    fields::optional_any_string_field(map, key)
        .ok()
        .flatten()
        .and_then(|field| field.0)
        .or(fallback)
}

fn debounce_field(map: &Map<String, Value>, fallback: u32) -> u32 {
    whole_number(map.get("debounceMs"))
        .filter(|whole| *whole <= u64::from(MAX_DEBOUNCE_MS))
        .and_then(|whole| u32::try_from(whole).ok())
        .unwrap_or(fallback)
}

fn timeout_field(map: &Map<String, Value>, fallback: u32) -> u32 {
    whole_number(map.get("requestTimeoutMs"))
        .filter(|whole| *whole > 0)
        .and_then(|whole| u32::try_from(whole).ok())
        .unwrap_or(fallback)
}

fn whole_number(value: Option<&Value>) -> Option<u64> {
    value.and_then(Value::as_u64)
}

fn target_history_codes(value: Option<&Value>) -> Vec<String> {
    let mut codes: Vec<String> = Vec::new();
    let Some(Value::Array(items)) = value else {
        return codes;
    };
    for item in items
        .iter()
        .filter_map(Value::as_str)
        .filter(|text| !text.is_empty())
    {
        fields::merge_unique_capped(&mut codes, item, TARGET_HISTORY_MAX);
    }
    codes
}

#[cfg(test)]
mod tests;
