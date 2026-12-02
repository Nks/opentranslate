use gtk::prelude::*;
use gtk::{Align, Box, Label, pango};
use libadwaita::prelude::*;
use libadwaita::{ActionRow, PreferencesGroup};

use crate::a11y::{
    named_action_row, named_button, named_combo_row, named_entry, named_icon_button,
    named_secret_entry, named_spin_button, named_switch,
};
use crate::settings::copy;
use crate::settings::widgets::{FieldControls, FieldEntry, ProviderControls, SecretControls};
use opentranslate_core::types::providers::{
    ProviderDescriptorDto, ProviderFieldGroup, ProviderFieldType, ProviderSecretField,
    ProviderSettingsField,
};

const SPIN_UNBOUNDED: f64 = f64::MAX;
const ENTRY_WIDTH_CHARS: i32 = 24;
const ICON_BROWSE: &str = "document-open-symbolic";

#[must_use]
pub fn build_provider_form(descriptor: &ProviderDescriptorDto) -> ProviderControls {
    let identity_group = PreferencesGroup::new();
    identity_group.set_title(&descriptor.display_name);
    identity_group.set_description(Some(&descriptor.description));

    let general_group = PreferencesGroup::new();
    general_group.set_title(copy::SECTION_GENERAL);
    let credentials_group = PreferencesGroup::new();
    credentials_group.set_title(copy::SECTION_CREDENTIALS);
    let advanced_group = PreferencesGroup::new();
    advanced_group.set_title(copy::SECTION_ADVANCED);

    let mut fields = Vec::new();
    for field in &descriptor.settings_fields {
        let controls = build_field(field);
        match field.group {
            ProviderFieldGroup::General => general_group.add(&row_of(&controls)),
            ProviderFieldGroup::Advanced => advanced_group.add(&row_of(&controls)),
        }
        if let FieldControls::FilePath { error_label, .. } = &controls {
            match field.group {
                ProviderFieldGroup::General => general_group.add(error_label),
                ProviderFieldGroup::Advanced => advanced_group.add(error_label),
            }
        }
        fields.push(FieldEntry {
            field_key: field.key.clone(),
            controls,
        });
    }

    let mut secrets = Vec::new();
    for field in &descriptor.secret_fields {
        let mut controls = build_secret(field);
        controls.provider_id.clone_from(&descriptor.id);
        credentials_group.add(&controls.row);
        credentials_group.add(&controls.vault_note);
        secrets.push(controls);
    }

    let (test_group, test_button, test_spinner, test_result) =
        build_test_row(&descriptor.display_name);

    ProviderControls {
        id: descriptor.id.clone(),
        identity_group,
        general_group,
        credentials_group,
        advanced_group,
        test_group,
        test_button,
        test_spinner,
        test_result,
        fields,
        secrets,
    }
}

fn build_field(field: &ProviderSettingsField) -> FieldControls {
    match field.r#type {
        ProviderFieldType::Boolean => {
            let row = named_action_row(&field.label, &field.label);
            let switch = named_switch(&field.label);
            switch.set_valign(Align::Center);
            row.add_suffix(&switch);
            row.set_activatable_widget(Some(&switch));
            apply_description(&row, field.description.as_deref());
            FieldControls::Switch { row, switch }
        }
        ProviderFieldType::Enum => {
            let combo = named_combo_row(&field.label, &field.label);
            combo.set_use_subtitle(true);
            let options = field.enum_options.clone().unwrap_or_default();
            let model = gtk::StringList::new(&[]);
            let values: Vec<String> = options
                .iter()
                .map(|option| {
                    model.append(&option.label);
                    option.value.clone()
                })
                .collect();
            combo.set_model(Some(&model));
            combo.set_tooltip_text(field.description.as_deref());
            FieldControls::Combo { combo, values }
        }
        ProviderFieldType::Number => {
            let row = named_action_row(&field.label, &field.label);
            let adjustment =
                gtk::Adjustment::new(0.0, -SPIN_UNBOUNDED, SPIN_UNBOUNDED, 1.0, 10.0, 0.0);
            let spin = named_spin_button(&field.label);
            spin.set_adjustment(&adjustment);
            spin.set_numeric(true);
            spin.set_valign(Align::Center);
            row.add_suffix(&spin);
            apply_description(&row, field.description.as_deref());
            FieldControls::Spin { row, spin }
        }
        ProviderFieldType::FilePath => {
            let row = named_action_row(&field.label, &field.label);
            let placeholder = field
                .placeholder
                .as_deref()
                .unwrap_or(copy::NO_FILE_SELECTED);
            row.set_subtitle(placeholder);
            row.set_tooltip_text(field.description.as_deref());
            let browse = named_icon_button(ICON_BROWSE, copy::BROWSE_LABEL);
            browse.set_tooltip_text(Some(copy::BROWSE_LABEL));
            browse.add_css_class("flat");
            browse.set_valign(Align::Center);
            row.add_suffix(&browse);
            FieldControls::FilePath {
                row,
                browse,
                error_label: build_error_label(),
            }
        }
        _ => {
            let row = named_action_row(&field.label, &field.label);
            let entry = named_entry(field.placeholder.as_deref(), &field.label);
            style_row_entry(&entry);
            row.add_suffix(&entry);
            apply_description(&row, field.description.as_deref());
            FieldControls::Text { row, entry }
        }
    }
}

fn style_row_entry(entry: &gtk::Entry) {
    entry.set_width_chars(ENTRY_WIDTH_CHARS);
    entry.set_max_width_chars(ENTRY_WIDTH_CHARS);
    entry.set_halign(Align::End);
    entry.set_valign(Align::Center);
}

fn build_secret(field: &ProviderSecretField) -> SecretControls {
    let row = named_action_row(&field.label, &field.label);
    let placeholder = field.placeholder.as_deref().unwrap_or(copy::ENTER_SECRET);
    let entry = named_secret_entry(Some(placeholder), &field.label);
    style_row_entry(&entry);
    let stored = Label::new(Some(copy::STORED));
    stored.add_css_class("success");
    stored.add_css_class("caption");
    stored.set_valign(Align::Center);
    stored.set_visible(false);
    row.add_suffix(&entry);
    row.add_suffix(&stored);
    if let Some(description) = field.description.as_deref() {
        row.set_subtitle(description);
    }
    let vault_note = Label::new(Some(copy::VAULT_NOTE));
    vault_note.add_css_class("dim-label");
    vault_note.add_css_class("caption");
    vault_note.set_wrap(true);
    vault_note.set_xalign(0.0);
    vault_note.set_visible(false);
    SecretControls {
        provider_id: String::new(),
        field_key: field.key.clone(),
        row,
        entry,
        stored,
        vault_note,
    }
}

fn build_test_row(display_name: &str) -> (PreferencesGroup, gtk::Button, gtk::Spinner, Label) {
    let group = PreferencesGroup::new();
    let row_box = Box::new(gtk::Orientation::Horizontal, 8);
    row_box.set_margin_top(4);
    row_box.set_margin_bottom(4);
    let button = named_button(copy::TEST_LABEL, &copy::test_connection_name(display_name));
    let spinner = gtk::Spinner::new();
    spinner.set_visible(false);
    spinner.set_valign(Align::Center);
    let result = Label::new(None);
    result.set_wrap(true);
    result.set_selectable(true);
    result.set_xalign(0.0);
    result.set_hexpand(true);
    result.set_halign(Align::Start);
    result.set_ellipsize(pango::EllipsizeMode::End);
    result.set_visible(false);
    row_box.append(&button);
    row_box.append(&spinner);
    row_box.append(&result);
    group.add(&row_box);
    (group, button, spinner, result)
}

fn build_error_label() -> Label {
    let label = Label::new(None);
    label.add_css_class("error");
    label.add_css_class("caption");
    label.set_wrap(true);
    label.set_selectable(true);
    label.set_xalign(0.0);
    label.set_halign(Align::Start);
    label.set_visible(false);
    label
}

fn row_of(controls: &FieldControls) -> ActionRow {
    match controls {
        FieldControls::Switch { row, .. }
        | FieldControls::Spin { row, .. }
        | FieldControls::Text { row, .. }
        | FieldControls::FilePath { row, .. } => row.clone(),
        FieldControls::Combo { combo, .. } => combo.clone().upcast(),
    }
}

fn apply_description(row: &ActionRow, description: Option<&str>) {
    if let Some(description) = description {
        row.set_subtitle(description);
    }
}
