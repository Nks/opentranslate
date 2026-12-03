use std::collections::HashMap;
use std::fmt;

use serde::de::{self, Deserializer, Visitor};
use serde::{Deserialize, Serialize};

use super::{CloseBehavior, HistoryRetentionMode, Theme};
use crate::types::providers::ProviderValue;
use crate::types::translation::SourceLanguageSelection;

#[cfg_attr(feature = "ffi", derive(uniffi::Record))]
#[derive(Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct SettingsPatch {
    pub app: Option<AppSettingsPatch>,
    pub providers: HashMap<String, ProviderSettingsPatch>,
}

impl fmt::Debug for SettingsPatch {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SettingsPatch")
            .field("app", &self.app)
            .field("providers", &self.providers)
            .finish()
    }
}

#[cfg_attr(feature = "ffi", derive(uniffi::Record))]
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettingsPatch {
    pub launch_at_startup: Option<bool>,
    pub theme: Option<Theme>,
    pub default_target_language: ClearableText,
    pub debounce_ms: Option<u32>,
    pub history_enabled: Option<bool>,
    pub history_retention_mode: Option<HistoryRetentionMode>,
    pub show_tray: Option<bool>,
    pub close_behavior: Option<CloseBehavior>,
    pub shortcuts: Option<ShortcutsPatch>,
    pub advanced: Option<AdvancedPatch>,
    pub active_provider: Option<ActiveProviderPatch>,
    pub target_history: Option<Vec<String>>,
}

#[cfg_attr(feature = "ffi", derive(uniffi::Record))]
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct ShortcutsPatch {
    pub quick_translate: Option<String>,
    pub open_main: Option<String>,
    pub quick_translate_enabled: Option<bool>,
}

#[cfg_attr(feature = "ffi", derive(uniffi::Record))]
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct AdvancedPatch {
    pub request_timeout_ms: Option<u32>,
}

#[cfg_attr(feature = "ffi", derive(uniffi::Record))]
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct ActiveProviderPatch {
    pub provider_id: ClearableText,
    pub source_selection: Option<SourceLanguageSelection>,
    pub target_language: ClearableText,
}

#[cfg_attr(feature = "ffi", derive(uniffi::Record))]
#[derive(Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(transparent, default)]
pub struct ProviderSettingsPatch {
    pub values: HashMap<String, ProviderValue>,
}

impl fmt::Debug for ProviderSettingsPatch {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ProviderSettingsPatch")
            .field("values", &self.values)
            .finish()
    }
}

#[cfg_attr(feature = "ffi", derive(uniffi::Enum))]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ClearableText {
    #[default]
    Keep,
    Clear,
    Set {
        text: String,
    },
}

impl ClearableText {
    #[must_use]
    pub fn set(text: &str) -> Self {
        Self::Set {
            text: text.to_owned(),
        }
    }
}

struct ClearableTextVisitor;

impl Visitor<'_> for ClearableTextVisitor {
    type Value = ClearableText;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a string or null")
    }

    fn visit_str<E: de::Error>(self, value: &str) -> Result<Self::Value, E> {
        Ok(ClearableText::set(value))
    }

    fn visit_string<E: de::Error>(self, value: String) -> Result<Self::Value, E> {
        Ok(ClearableText::Set { text: value })
    }

    fn visit_unit<E: de::Error>(self) -> Result<Self::Value, E> {
        Ok(ClearableText::Clear)
    }

    fn visit_none<E: de::Error>(self) -> Result<Self::Value, E> {
        Ok(ClearableText::Clear)
    }
}

impl<'de> Deserialize<'de> for ClearableText {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(ClearableTextVisitor)
    }
}

struct ProviderValueVisitor;

impl Visitor<'_> for ProviderValueVisitor {
    type Value = ProviderValue;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a boolean, string, whole number or null")
    }

    fn visit_bool<E: de::Error>(self, value: bool) -> Result<Self::Value, E> {
        Ok(ProviderValue::Boolean { value })
    }

    fn visit_str<E: de::Error>(self, value: &str) -> Result<Self::Value, E> {
        Ok(ProviderValue::text(value))
    }

    fn visit_string<E: de::Error>(self, value: String) -> Result<Self::Value, E> {
        Ok(ProviderValue::Text { text: value })
    }

    fn visit_u64<E: de::Error>(self, value: u64) -> Result<Self::Value, E> {
        u32::try_from(value)
            .map(|whole| ProviderValue::Number { value: whole })
            .map_err(|_| de::Error::invalid_value(de::Unexpected::Unsigned(value), &self))
    }

    fn visit_unit<E: de::Error>(self) -> Result<Self::Value, E> {
        Ok(ProviderValue::Clear)
    }

    fn visit_none<E: de::Error>(self) -> Result<Self::Value, E> {
        Ok(ProviderValue::Clear)
    }
}

impl<'de> Deserialize<'de> for ProviderValue {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(ProviderValueVisitor)
    }
}

impl Serialize for ProviderValue {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Boolean { value } => serializer.serialize_bool(*value),
            Self::Text { text } => serializer.serialize_str(text),
            Self::Number { value } => serializer.serialize_u32(*value),
            Self::Clear => serializer.serialize_none(),
        }
    }
}

#[cfg(test)]
mod tests;
