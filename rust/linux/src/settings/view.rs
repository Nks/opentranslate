use opentranslate_core::types::js_number::JsNumber;
use opentranslate_core::types::providers::{
    ProviderDescriptorDto, ProviderFieldGroup, ProviderFieldType, ProviderSettingsField,
};
use opentranslate_core::types::settings::{HistoryRetentionMode, Theme};
use serde_json::{Map, Value};

use super::slices::{boolean_value, enum_index, field_visible, number_value};
use super::state::SettingsState;

#[derive(Clone, Debug, PartialEq)]
pub struct GeneralSnapshot {
    pub theme_index: u32,
    pub debounce: f64,
    pub history_enabled: bool,
    pub retention_index: u32,
    pub tray_note: Option<String>,
    pub read_only_note: Option<String>,
    pub save_error: Option<String>,
    pub controls_enabled: bool,
}

#[must_use]
pub fn general_snapshot(state: &SettingsState, tray_note_active: bool) -> GeneralSnapshot {
    GeneralSnapshot {
        theme_index: theme_index(state.app.theme),
        debounce: f64::from(state.app.debounce_ms),
        history_enabled: state.app.history_enabled,
        retention_index: retention_index(state.app.history_retention_mode),
        tray_note: if tray_note_active {
            Some(super::copy::TRAY_HOST_NOTE.to_owned())
        } else {
            None
        },
        read_only_note: state.read_only_note.clone(),
        save_error: state.save_error.clone(),
        controls_enabled: state.loaded,
    }
}

#[must_use]
pub fn theme_index(theme: Theme) -> u32 {
    match theme {
        Theme::System => 0,
        Theme::Light => 1,
        Theme::Dark => 2,
    }
}

#[must_use]
pub fn theme_at(index: u32) -> Theme {
    match index {
        1 => Theme::Light,
        2 => Theme::Dark,
        _ => Theme::System,
    }
}

#[must_use]
pub fn retention_index(mode: HistoryRetentionMode) -> u32 {
    match mode {
        HistoryRetentionMode::Forever => 0,
        HistoryRetentionMode::Last30Days => 1,
        HistoryRetentionMode::Last100Entries => 2,
    }
}

#[must_use]
pub fn retention_at(index: u32) -> HistoryRetentionMode {
    match index {
        1 => HistoryRetentionMode::Last30Days,
        2 => HistoryRetentionMode::Last100Entries,
        _ => HistoryRetentionMode::Forever,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ControlSnapshot {
    Switch {
        active: bool,
    },
    Combo {
        selected: u32,
    },
    Spin {
        value: f64,
    },
    Text {
        text: String,
    },
    FilePath {
        text: String,
        browse_enabled: bool,
        error: Option<String>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct FieldSnapshot {
    pub form_key: String,
    pub visible: bool,
    pub control: ControlSnapshot,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SecretSnapshot {
    pub form_key: String,
    pub typed_text: String,
    pub stored: bool,
    pub vault_note: bool,
}

#[derive(Clone, Debug, PartialEq)]
#[allow(clippy::struct_excessive_bools)]
pub struct ProviderSnapshot {
    pub id: String,
    pub general_visible: bool,
    pub credentials_visible: bool,
    pub advanced_visible: bool,
    pub fields: Vec<FieldSnapshot>,
    pub secrets: Vec<SecretSnapshot>,
    pub testing: bool,
    pub test_result: Option<String>,
    pub test_result_green: bool,
    pub picking: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProvidersSnapshot {
    pub empty: bool,
    pub read_only_note: Option<String>,
    pub save_error: Option<String>,
    pub controls_enabled: bool,
    pub providers: Vec<ProviderSnapshot>,
}

#[must_use]
pub fn providers_snapshot(state: &SettingsState) -> ProvidersSnapshot {
    ProvidersSnapshot {
        empty: state.descriptors.is_empty(),
        read_only_note: state.read_only_note.clone(),
        save_error: state.save_error.clone(),
        controls_enabled: state.loaded,
        providers: state
            .descriptors
            .iter()
            .map(|descriptor| provider_snapshot(state, descriptor))
            .collect(),
    }
}

fn provider_snapshot(
    state: &SettingsState,
    descriptor: &ProviderDescriptorDto,
) -> ProviderSnapshot {
    let slice = state.slice(&descriptor.id);
    let fields: Vec<FieldSnapshot> = descriptor
        .settings_fields
        .iter()
        .map(|field| field_snapshot(state, &descriptor.id, field, &slice))
        .collect();
    let visible_field = |group: ProviderFieldGroup| {
        fields
            .iter()
            .zip(descriptor.settings_fields.iter())
            .any(|(snapshot, field)| snapshot.visible && field.group == group)
    };
    ProviderSnapshot {
        id: descriptor.id.clone(),
        general_visible: visible_field(ProviderFieldGroup::General),
        credentials_visible: !descriptor.secret_fields.is_empty(),
        advanced_visible: visible_field(ProviderFieldGroup::Advanced),
        secrets: descriptor
            .secret_fields
            .iter()
            .map(|field| SecretSnapshot {
                form_key: SettingsState::form_key(&descriptor.id, &field.key),
                typed_text: state.typed_secret(&descriptor.id, &field.key).to_owned(),
                stored: state
                    .secret_presence
                    .get(&descriptor.id)
                    .is_some_and(|present| *present),
                vault_note: state.ephemeral_providers.contains(&descriptor.id),
            })
            .collect(),
        testing: state.is_testing(&descriptor.id),
        test_result: state.test_results.get(&descriptor.id).cloned(),
        test_result_green: state
            .test_results
            .get(&descriptor.id)
            .is_some_and(|text| text.starts_with("OK")),
        fields,
        picking: state.picking_field.clone(),
    }
}

fn field_snapshot(
    state: &SettingsState,
    provider_id: &str,
    field: &ProviderSettingsField,
    slice: &Map<String, Value>,
) -> FieldSnapshot {
    let stored = slice.get(&field.key);
    FieldSnapshot {
        form_key: SettingsState::form_key(provider_id, &field.key),
        visible: field_visible(field, slice),
        control: match field.r#type {
            ProviderFieldType::Boolean => ControlSnapshot::Switch {
                active: boolean_value(stored),
            },
            ProviderFieldType::Enum => ControlSnapshot::Combo {
                selected: enum_index(&enum_values(field), stored),
            },
            ProviderFieldType::Number => ControlSnapshot::Spin {
                value: number_value(stored),
            },
            ProviderFieldType::FilePath => ControlSnapshot::FilePath {
                text: stored_text(stored),
                browse_enabled: !state.is_picking(provider_id, &field.key),
                error: state.file_error(provider_id, &field.key).cloned(),
            },
            _ => ControlSnapshot::Text {
                text: stored_text(stored),
            },
        },
    }
}

fn enum_values(field: &ProviderSettingsField) -> Vec<String> {
    let Some(options) = field.enum_options.as_ref() else {
        return Vec::new();
    };
    options.iter().map(|option| option.value.clone()).collect()
}

fn stored_text(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Number(number)) => number
            .as_f64()
            .map_or_else(String::new, |value| JsNumber::new(value).to_text()),
        _ => String::new(),
    }
}

#[cfg(test)]
#[path = "view_tests.rs"]
mod tests;
