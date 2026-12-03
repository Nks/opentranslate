use serde_json::{Map, Value};

use crate::settings::accelerator::{SettingsPlatform, validate_quick_translate_shortcut};
use crate::settings::fields::{
    FieldError, OptionalField, bool_field, non_empty_string_field, object_field, optional_text,
    timeout_field,
};
use crate::types::settings::{ActiveProviderSelection, AdvancedSettings, ShortcutsSettings};
use crate::types::translation::SourceLanguageSelection;

const QUICK_TRANSLATE_MESSAGE: &str = "Invalid quick-translate shortcut accelerator";

pub(crate) fn parse_child<T, F>(
    map: &Map<String, Value>,
    key: &'static str,
    parse: F,
) -> Result<Option<T>, FieldError>
where
    F: FnOnce(&Map<String, Value>) -> Result<T, FieldError>,
{
    let Some(child) = object_field(map, key)? else {
        return Ok(None);
    };
    parse(child).map(Some).map_err(|issue| issue.under(key))
}

pub(crate) struct ShortcutsPatch {
    quick_translate: Option<String>,
    open_main: Option<String>,
    quick_translate_enabled: Option<bool>,
}

impl ShortcutsPatch {
    pub(crate) fn parse(
        map: &Map<String, Value>,
        platform: SettingsPlatform,
    ) -> Result<Self, FieldError> {
        Ok(Self {
            quick_translate: shortcut_field(map, platform)?,
            open_main: non_empty_string_field(map, "openMain")?,
            quick_translate_enabled: bool_field(map, "quickTranslateEnabled")?,
        })
    }

    pub(crate) fn merge_into(&self, shortcuts: &mut ShortcutsSettings) {
        if let Some(accelerator) = &self.quick_translate {
            shortcuts.quick_translate.clone_from(accelerator);
        }
        if let Some(open_main) = &self.open_main {
            shortcuts.open_main.clone_from(open_main);
        }
        if let Some(enabled) = self.quick_translate_enabled {
            shortcuts.quick_translate_enabled = enabled;
        }
    }
}

fn shortcut_field(
    map: &Map<String, Value>,
    platform: SettingsPlatform,
) -> Result<Option<String>, FieldError> {
    match map.get("quickTranslate") {
        None => Ok(None),
        Some(Value::String(text))
            if !text.is_empty() && validate_quick_translate_shortcut(text, platform).is_empty() =>
        {
            Ok(Some(text.clone()))
        }
        Some(_) => Err(FieldError::new(
            "quickTranslate".to_owned(),
            QUICK_TRANSLATE_MESSAGE,
        )),
    }
}

pub(crate) struct AdvancedPatch {
    request_timeout_ms: Option<u32>,
}

impl AdvancedPatch {
    pub(crate) fn parse(map: &Map<String, Value>) -> Result<Self, FieldError> {
        Ok(Self {
            request_timeout_ms: timeout_field(map, "requestTimeoutMs")?,
        })
    }

    pub(crate) fn merge_into(&self, advanced: &mut AdvancedSettings) {
        if let Some(timeout) = self.request_timeout_ms {
            advanced.request_timeout_ms = timeout;
        }
    }
}

pub(crate) struct ActiveProviderPatch {
    provider_id: Option<OptionalField>,
    source_selection: Option<SourceLanguageSelection>,
    target_language: Option<OptionalField>,
}

impl ActiveProviderPatch {
    pub(crate) fn parse(map: &Map<String, Value>) -> Result<Self, FieldError> {
        Ok(Self {
            provider_id: optional_text(map, "providerId")?,
            source_selection: source_selection_field(map)?,
            target_language: optional_text(map, "targetLanguage")?,
        })
    }

    pub(crate) fn merge_into(&self, active: &mut ActiveProviderSelection) {
        if let Some(provider_id) = &self.provider_id {
            active.provider_id.clone_from(&provider_id.0);
        }
        if let Some(selection) = &self.source_selection {
            active.source_selection = selection.clone();
        }
        if let Some(target) = &self.target_language {
            active.target_language.clone_from(&target.0);
        }
    }
}

fn source_selection_field(
    map: &Map<String, Value>,
) -> Result<Option<SourceLanguageSelection>, FieldError> {
    let Some(value) = map.get("sourceSelection") else {
        return Ok(None);
    };
    match serde_json::from_value::<SourceLanguageSelection>(value.clone()) {
        Ok(SourceLanguageSelection::Explicit { code }) if code.is_empty() => Err(FieldError::new(
            "sourceSelection".to_owned(),
            "explicit mode needs a non-empty code",
        )),
        Ok(selection) => Ok(Some(selection)),
        Err(_) => Err(FieldError::new(
            "sourceSelection".to_owned(),
            "must be mode auto or explicit",
        )),
    }
}
