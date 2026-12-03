use serde_json::{Map, Value};

use crate::error::CoreError;
use crate::settings::accelerator::SettingsPlatform;
use crate::settings::defaults::TARGET_HISTORY_MAX;
use crate::settings::fields::{
    FieldError, OptionalField, app_field_error, bool_field, debounce_field, merge_unique_capped,
    optional_text, provider_slice_error, typed_field, unknown_keys, update_error,
};
use crate::settings::nested::{ActiveProviderPatch, AdvancedPatch, ShortcutsPatch, parse_child};
use crate::settings::slices::ProvidersPatch;
use crate::types::settings::{
    AppSettings, CloseBehavior, HistoryRetentionMode, SettingsFile, SettingsPatch,
    SettingsSnapshot, Theme,
};

const SHAPE_TAIL: &str = "must be an object";
const APP_KEYS: [&str; 12] = [
    "launchAtStartup",
    "theme",
    "defaultTargetLanguage",
    "debounceMs",
    "historyEnabled",
    "historyRetentionMode",
    "showTray",
    "closeBehavior",
    "shortcuts",
    "advanced",
    "activeProvider",
    "targetHistory",
];
const SHORTCUT_KEYS: [&str; 3] = ["quickTranslate", "openMain", "quickTranslateEnabled"];
const ADVANCED_KEYS: [&str; 1] = ["requestTimeoutMs"];
const ACTIVE_PROVIDER_KEYS: [&str; 3] = ["providerId", "sourceSelection", "targetLanguage"];

pub(crate) struct Update {
    app: Option<AppPatch>,
    providers: Option<ProvidersPatch>,
    app_unknown: Map<String, Value>,
    shortcuts_unknown: Map<String, Value>,
    advanced_unknown: Map<String, Value>,
    active_provider_unknown: Map<String, Value>,
}

impl Update {
    pub(crate) fn parse(
        patch: &SettingsPatch,
        platform: SettingsPlatform,
    ) -> Result<Self, CoreError> {
        let app_map = match patch.app.as_ref() {
            Some(Value::Object(map)) => Some(map),
            Some(_) => return Err(update_error("app", SHAPE_TAIL)),
            None => None,
        };
        let providers_map = match patch.providers.as_ref() {
            Some(Value::Object(map)) => Some(map),
            Some(_) => return Err(update_error("providers", SHAPE_TAIL)),
            None => None,
        };
        let app = app_map
            .map(|map| {
                AppPatch::parse(map, platform)
                    .map_err(|issue| app_field_error(&issue.field, issue.tail))
            })
            .transpose()?;
        let providers = providers_map
            .map(|map| {
                ProvidersPatch::parse(map)
                    .map_err(|(provider_id, tail)| provider_slice_error(provider_id, &tail))
            })
            .transpose()?;
        Ok(Self {
            app,
            providers,
            app_unknown: nested_unknown(app_map, &APP_KEYS),
            shortcuts_unknown: nested_child_unknown(app_map, "shortcuts", &SHORTCUT_KEYS),
            advanced_unknown: nested_child_unknown(app_map, "advanced", &ADVANCED_KEYS),
            active_provider_unknown: nested_child_unknown(
                app_map,
                "activeProvider",
                &ACTIVE_PROVIDER_KEYS,
            ),
        })
    }

    pub(crate) fn apply(&self, file: &mut SettingsFile) {
        if let Some(app) = &self.app {
            app.merge_into(&mut file.app);
        }
        if let Some(providers) = &self.providers {
            providers.merge_into(&mut file.providers);
        }
    }

    pub(crate) fn graft_unknown(&self, snapshot: &mut SettingsSnapshot) {
        snapshot.app.unknown.clone_from(&self.app_unknown);
        snapshot
            .app
            .shortcuts
            .unknown
            .clone_from(&self.shortcuts_unknown);
        snapshot
            .app
            .advanced
            .unknown
            .clone_from(&self.advanced_unknown);
        snapshot
            .app
            .active_provider
            .unknown
            .clone_from(&self.active_provider_unknown);
    }
}

fn nested_unknown(map: Option<&Map<String, Value>>, known: &[&str]) -> Map<String, Value> {
    map.map_or_else(Map::new, |inner| unknown_keys(inner, known))
}

fn nested_child_unknown(
    map: Option<&Map<String, Value>>,
    key: &str,
    known: &[&str],
) -> Map<String, Value> {
    map.and_then(|inner| inner.get(key))
        .and_then(Value::as_object)
        .map_or_else(Map::new, |child| unknown_keys(child, known))
}

pub(crate) struct AppPatch {
    launch_at_startup: Option<bool>,
    theme: Option<Theme>,
    default_target_language: Option<OptionalField>,
    debounce_ms: Option<u32>,
    history_enabled: Option<bool>,
    history_retention_mode: Option<HistoryRetentionMode>,
    show_tray: Option<bool>,
    close_behavior: Option<CloseBehavior>,
    shortcuts: Option<ShortcutsPatch>,
    advanced: Option<AdvancedPatch>,
    active_provider: Option<ActiveProviderPatch>,
    target_history: Option<Vec<String>>,
}

impl AppPatch {
    fn parse(map: &Map<String, Value>, platform: SettingsPlatform) -> Result<Self, FieldError> {
        Ok(Self {
            launch_at_startup: bool_field(map, "launchAtStartup")?,
            theme: typed_field(map, "theme", "must be system, light or dark")?,
            default_target_language: optional_text(map, "defaultTargetLanguage")?,
            debounce_ms: debounce_field(map, "debounceMs")?,
            history_enabled: bool_field(map, "historyEnabled")?,
            history_retention_mode: typed_field(
                map,
                "historyRetentionMode",
                "must be forever, last-30-days or last-100-entries",
            )?,
            show_tray: bool_field(map, "showTray")?,
            close_behavior: typed_field(map, "closeBehavior", "must be ask, hide or quit")?,
            shortcuts: parse_child(map, "shortcuts", |inner| {
                ShortcutsPatch::parse(inner, platform)
            })?,
            advanced: parse_child(map, "advanced", AdvancedPatch::parse)?,
            active_provider: parse_child(map, "activeProvider", ActiveProviderPatch::parse)?,
            target_history: target_history_field(map)?,
        })
    }

    fn merge_into(&self, app: &mut AppSettings) {
        if let Some(value) = self.launch_at_startup {
            app.launch_at_startup = value;
        }
        if let Some(theme) = self.theme {
            app.theme = theme;
        }
        if let Some(language) = &self.default_target_language {
            app.default_target_language.clone_from(&language.0);
        }
        if let Some(debounce) = self.debounce_ms {
            app.debounce_ms = debounce;
        }
        if let Some(value) = self.history_enabled {
            app.history_enabled = value;
        }
        if let Some(mode) = self.history_retention_mode {
            app.history_retention_mode = mode;
        }
        if let Some(value) = self.show_tray {
            app.show_tray = value;
        }
        if let Some(behavior) = self.close_behavior {
            app.close_behavior = behavior;
        }
        if let Some(shortcuts) = &self.shortcuts {
            shortcuts.merge_into(&mut app.shortcuts);
        }
        if let Some(advanced) = &self.advanced {
            advanced.merge_into(&mut app.advanced);
        }
        if let Some(active) = &self.active_provider {
            active.merge_into(&mut app.active_provider);
        }
        if let Some(history) = &self.target_history {
            app.target_history.clone_from(history);
        }
    }
}

fn target_history_field(map: &Map<String, Value>) -> Result<Option<Vec<String>>, FieldError> {
    let issue = FieldError::new(
        "targetHistory".to_owned(),
        "must be an array of non-empty language codes",
    );
    match map.get("targetHistory") {
        None => Ok(None),
        Some(Value::Array(items)) => {
            let mut codes: Vec<String> = Vec::new();
            for item in items {
                let Value::String(text) = item else {
                    return Err(issue);
                };
                if text.is_empty() {
                    return Err(issue);
                }
                merge_unique_capped(&mut codes, text, TARGET_HISTORY_MAX);
            }
            Ok(Some(codes))
        }
        Some(_) => Err(issue),
    }
}
