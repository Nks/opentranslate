use gtk::prelude::*;
use libadwaita::prelude::*;

use super::advanced::AdvancedSnapshot;
use super::copy;
use super::shortcuts::ShortcutsSnapshot;
use super::view::{
    ControlSnapshot, FieldSnapshot, GeneralSnapshot, ProviderSnapshot, ProvidersSnapshot,
    SecretSnapshot,
};
use super::widgets::{
    FieldControls, FieldEntry, ProviderControls, SecretControls, SettingsWidgets,
};
use crate::a11y::{named_button_text, set_named_button_text};

pub fn render_all(
    widgets: &SettingsWidgets,
    general: &GeneralSnapshot,
    providers: &ProvidersSnapshot,
    shortcuts: &ShortcutsSnapshot,
    advanced: &AdvancedSnapshot,
) {
    widgets.general.page.set_sensitive(general.controls_enabled);
    widgets
        .providers_page
        .set_sensitive(providers.controls_enabled);
    render_note(
        &widgets.general.read_only_label,
        general.read_only_note.as_deref(),
    );
    render_note(
        &widgets.general.save_error_label,
        general.save_error.as_deref(),
    );
    render_note(
        &widgets.providers_read_only,
        providers.read_only_note.as_deref(),
    );
    render_note(
        &widgets.providers_save_error,
        providers.save_error.as_deref(),
    );
    render_general(widgets, general);
    render_providers(widgets, providers);
    render_shortcuts(widgets, shortcuts);
    render_advanced(widgets, advanced);
}

fn render_shortcuts(widgets: &SettingsWidgets, snapshot: &ShortcutsSnapshot) {
    use super::shortcuts::RecorderSide;
    let controls = &widgets.shortcuts;
    controls.page.set_sensitive(snapshot.controls_enabled);
    render_note(
        &controls.read_only_label,
        snapshot.read_only_note.as_deref(),
    );
    render_note(&controls.save_error_label, snapshot.save_error.as_deref());
    if named_button_text(&controls.recorder_button) != snapshot.button_text {
        set_named_button_text(&controls.recorder_button, &snapshot.button_text);
    }
    controls
        .cancel_button
        .set_visible(snapshot.side_button == RecorderSide::Cancel);
    controls
        .clear_button
        .set_visible(snapshot.side_button == RecorderSide::Clear);
    controls.enabled_switch.set_active(snapshot.enabled);
    if let Some(note) = snapshot.unavailable_reason.as_deref() {
        controls.recorder_row.set_sensitive(false);
        controls.enable_row.set_sensitive(false);
        controls.recorder_row.set_subtitle(note);
    } else {
        controls.recorder_row.set_sensitive(true);
        controls.enable_row.set_sensitive(true);
        controls.recorder_row.set_subtitle(copy::RECORDER_HELP);
    }
}

fn render_advanced(widgets: &SettingsWidgets, snapshot: &AdvancedSnapshot) {
    let controls = &widgets.advanced;
    controls.page.set_sensitive(snapshot.controls_enabled);
    render_note(
        &controls.read_only_label,
        snapshot.read_only_note.as_deref(),
    );
    render_note(&controls.save_error_label, snapshot.save_error.as_deref());
    if snapshot.timeout.is_finite() {
        controls.timeout_spin.set_value(snapshot.timeout);
    }
}

fn render_general(widgets: &SettingsWidgets, snapshot: &GeneralSnapshot) {
    widgets
        .general
        .theme_combo
        .set_selected(snapshot.theme_index);
    if snapshot.debounce.is_finite() {
        widgets.general.debounce_spin.set_value(snapshot.debounce);
    }
    widgets
        .general
        .history_switch
        .set_active(snapshot.history_enabled);
    widgets
        .general
        .retention_combo
        .set_selected(snapshot.retention_index);
    render_note(
        &widgets.general.tray_note_label,
        snapshot.tray_note.as_deref(),
    );
}

fn render_providers(widgets: &SettingsWidgets, snapshot: &ProvidersSnapshot) {
    widgets.providers_empty_group.set_visible(snapshot.empty);
    for (controls, provider) in widgets.providers.iter().zip(snapshot.providers.iter()) {
        render_provider(controls, provider);
    }
}

fn render_provider(controls: &ProviderControls, snapshot: &ProviderSnapshot) {
    controls.general_group.set_visible(snapshot.general_visible);
    controls
        .credentials_group
        .set_visible(snapshot.credentials_visible);
    controls
        .advanced_group
        .set_visible(snapshot.advanced_visible);
    for (field, field_snapshot) in controls.fields.iter().zip(snapshot.fields.iter()) {
        render_field(field, field_snapshot);
    }
    for (secret, secret_snapshot) in controls.secrets.iter().zip(snapshot.secrets.iter()) {
        render_secret(secret, secret_snapshot);
    }
    controls.test_button.set_sensitive(!snapshot.testing);
    controls.test_spinner.set_visible(snapshot.testing);
    controls.test_spinner.set_spinning(snapshot.testing);
    render_test_result(controls, snapshot);
}

fn render_field(field: &FieldEntry, snapshot: &FieldSnapshot) {
    match &field.controls {
        FieldControls::Switch { row, switch } => {
            row.set_visible(snapshot.visible);
            if let ControlSnapshot::Switch { active } = &snapshot.control {
                switch.set_active(*active);
            }
        }
        FieldControls::Combo { combo, .. } => {
            combo.set_visible(snapshot.visible);
            if let ControlSnapshot::Combo { selected } = &snapshot.control {
                combo.set_selected(*selected);
            }
        }
        FieldControls::Spin { row, spin } => {
            row.set_visible(snapshot.visible);
            if let ControlSnapshot::Spin { value } = &snapshot.control
                && value.is_finite()
            {
                spin.set_value(*value);
            }
        }
        FieldControls::Text { row, entry } => {
            row.set_visible(snapshot.visible);
            if let ControlSnapshot::Text { text } = &snapshot.control {
                set_entry_text(entry, text);
            }
        }
        FieldControls::FilePath {
            row,
            browse,
            error_label,
        } => {
            row.set_visible(snapshot.visible);
            if let ControlSnapshot::FilePath {
                text,
                browse_enabled,
                error,
            } = &snapshot.control
            {
                row.set_subtitle(if text.is_empty() {
                    copy::NO_FILE_SELECTED
                } else {
                    text.as_str()
                });
                browse.set_sensitive(*browse_enabled);
                match error {
                    Some(text) => {
                        error_label.set_label(text);
                        error_label.set_visible(true);
                    }
                    None => error_label.set_visible(false),
                }
            }
        }
    }
}

fn render_secret(controls: &SecretControls, snapshot: &SecretSnapshot) {
    set_entry_text(&controls.entry, &snapshot.typed_text);
    controls.stored.set_visible(snapshot.stored);
    controls.vault_note.set_visible(snapshot.vault_note);
}

fn render_test_result(controls: &ProviderControls, snapshot: &ProviderSnapshot) {
    match &snapshot.test_result {
        Some(text) => {
            controls.test_result.set_label(text);
            controls.test_result.set_visible(true);
            if snapshot.test_result_green {
                controls.test_result.add_css_class("success");
                controls.test_result.remove_css_class("error");
            } else {
                controls.test_result.add_css_class("error");
                controls.test_result.remove_css_class("success");
            }
        }
        None => controls.test_result.set_visible(false),
    }
}

fn render_note(label: &gtk::Label, note: Option<&str>) {
    match note {
        Some(text) => {
            label.set_label(text);
            label.set_visible(true);
        }
        None => label.set_visible(false),
    }
}

fn set_entry_text(entry: &gtk::Entry, text: &str) {
    if entry.text().as_str() != text {
        entry.set_text(text);
    }
}

#[cfg(test)]
#[path = "render_tests.rs"]
mod tests;
