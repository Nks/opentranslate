use crate::error::CoreError;
use crate::settings::accelerator::SettingsPlatform;
use crate::settings::defaults::{MAX_DEBOUNCE_MS, TARGET_HISTORY_MAX};
use crate::settings::fields::{FieldError, app_field_error, merge_unique_capped, set_clearable};
use crate::settings::nested::{merge_active_provider, merge_advanced, merge_shortcuts};
use crate::settings::slices::merge_providers;
use crate::types::settings::{
    AppSettings, AppSettingsPatch, ClearableText, SettingsFile, SettingsPatch,
};

const DEBOUNCE_TAIL: &str = "must be a whole number of milliseconds from 0 to 5000";
const TARGET_HISTORY_TAIL: &str = "must be an array of non-empty language codes";

pub(crate) fn apply(
    patch: &SettingsPatch,
    file: &mut SettingsFile,
    platform: SettingsPlatform,
) -> Result<(), CoreError> {
    if let Some(app) = &patch.app {
        apply_app(app, &mut file.app, platform)?;
    }
    merge_providers(&patch.providers, &mut file.providers)
}

fn apply_app(
    app: &AppSettingsPatch,
    settings: &mut AppSettings,
    platform: SettingsPlatform,
) -> Result<(), CoreError> {
    if let Some(value) = app.launch_at_startup {
        settings.launch_at_startup = value;
    }
    if let Some(theme) = app.theme {
        settings.theme = theme;
    }
    apply_clearable(
        &mut settings.default_target_language,
        &app.default_target_language,
        "defaultTargetLanguage",
    )?;
    if app.debounce_ms.is_some_and(|ms| ms > MAX_DEBOUNCE_MS) {
        return Err(app_field_error("debounceMs", DEBOUNCE_TAIL));
    }
    if let Some(ms) = app.debounce_ms {
        settings.debounce_ms = ms;
    }
    if let Some(value) = app.history_enabled {
        settings.history_enabled = value;
    }
    if let Some(mode) = app.history_retention_mode {
        settings.history_retention_mode = mode;
    }
    if let Some(value) = app.show_tray {
        settings.show_tray = value;
    }
    if let Some(behavior) = app.close_behavior {
        settings.close_behavior = behavior;
    }
    if let Some(shortcuts) = &app.shortcuts {
        merge_shortcuts(shortcuts, &mut settings.shortcuts, platform)
            .map_err(|issue| app_error(&issue))?;
    }
    if let Some(advanced) = &app.advanced {
        merge_advanced(advanced, &mut settings.advanced).map_err(|issue| app_error(&issue))?;
    }
    if let Some(active) = &app.active_provider {
        merge_active_provider(active, &mut settings.active_provider)
            .map_err(|issue| app_error(&issue))?;
    }
    if let Some(codes) = &app.target_history {
        settings.target_history = target_history_codes(codes)?;
    }
    Ok(())
}

fn app_error(issue: &FieldError) -> CoreError {
    app_field_error(&issue.field, issue.tail)
}

fn apply_clearable(
    target: &mut Option<String>,
    value: &ClearableText,
    field: &'static str,
) -> Result<(), CoreError> {
    set_clearable(target, value, field.to_owned()).map_err(|issue| app_error(&issue))
}

fn target_history_codes(codes: &[String]) -> Result<Vec<String>, CoreError> {
    if codes.iter().any(String::is_empty) {
        return Err(app_field_error("targetHistory", TARGET_HISTORY_TAIL));
    }
    let mut merged: Vec<String> = Vec::new();
    for code in codes {
        merge_unique_capped(&mut merged, code, TARGET_HISTORY_MAX);
    }
    Ok(merged)
}
