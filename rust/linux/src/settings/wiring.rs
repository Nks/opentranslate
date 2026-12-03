use std::cell::Cell;
use std::rc::Rc;

use gtk::prelude::*;
use libadwaita::prelude::*;
use opentranslate_core::types::providers::ProviderValue;

use super::controller::SettingsWindow;
use super::flow::{SettingsSession, rounded_milliseconds};
use super::view;
use super::widgets::{FieldControls, FieldEntry};

pub(super) fn wire_general(window: &Rc<SettingsWindow>) {
    let session = Rc::clone(&window.session);
    let syncing = Rc::clone(&window.syncing);
    let theme_combo = window.widgets.general.theme_combo.clone();
    window
        .widgets
        .general
        .theme_combo
        .connect_selected_notify(move |_| {
            if syncing.get() {
                return;
            }
            session.change_theme(view::theme_at(theme_combo.selected()));
        });
    let session = Rc::clone(&window.session);
    let syncing = Rc::clone(&window.syncing);
    let retention_combo = window.widgets.general.retention_combo.clone();
    window
        .widgets
        .general
        .retention_combo
        .connect_selected_notify(move |_| {
            if syncing.get() {
                return;
            }
            session.change_retention(view::retention_at(retention_combo.selected()));
        });
    let session = Rc::clone(&window.session);
    let syncing = Rc::clone(&window.syncing);
    let debounce_spin = window.widgets.general.debounce_spin.clone();
    window
        .widgets
        .general
        .debounce_spin
        .connect_value_changed(move |_| {
            if syncing.get() {
                return;
            }
            session.change_debounce(debounce_spin.value());
        });
    let session = Rc::clone(&window.session);
    let syncing = Rc::clone(&window.syncing);
    window
        .widgets
        .general
        .history_switch
        .connect_state_set(move |_switch, desired| history_state_set(&syncing, &session, desired));
}

pub(super) fn wire_providers(window: &Rc<SettingsWindow>) {
    for controls in &window.widgets.providers {
        let provider_id = controls.id.clone();
        for field in &controls.fields {
            wire_field(window, &provider_id, field);
        }
        for secret in &controls.secrets {
            let session = Rc::clone(&window.session);
            let syncing = Rc::clone(&window.syncing);
            let entry = secret.entry.clone();
            let provider_id = provider_id.clone();
            let field_key = secret.field_key.clone();
            secret.entry.connect_changed(move |_| {
                if syncing.get() {
                    return;
                }
                session.change_secret(&provider_id, &field_key, entry.text().as_str());
            });
        }
        let session = Rc::clone(&window.session);
        let testing_provider = provider_id.clone();
        controls
            .test_button
            .connect_clicked(move |_| session.test_connection(&testing_provider));
    }
}

fn wire_field(window: &Rc<SettingsWindow>, provider_id: &str, field: &FieldEntry) {
    match &field.controls {
        FieldControls::Switch { switch, .. } => {
            let session = Rc::clone(&window.session);
            let syncing = Rc::clone(&window.syncing);
            let provider_id = provider_id.to_owned();
            let field_key = field.field_key.clone();
            switch.connect_state_set(move |_switch, desired| {
                provider_switch_state_set(&syncing, &session, &provider_id, &field_key, desired)
            });
        }
        FieldControls::Combo { combo, values } => {
            let session = Rc::clone(&window.session);
            let syncing = Rc::clone(&window.syncing);
            let combo_widget = combo.clone();
            let values = values.clone();
            let provider_id = provider_id.to_owned();
            let field_key = field.field_key.clone();
            combo.connect_selected_notify(move |_| {
                if syncing.get() {
                    return;
                }
                let index = usize::try_from(combo_widget.selected()).unwrap_or(0);
                if let Some(value) = values.get(index) {
                    session.change_provider_field(
                        &provider_id,
                        &field_key,
                        &ProviderValue::from(value.clone()),
                    );
                }
            });
        }
        FieldControls::Spin { spin, .. } => {
            let session = Rc::clone(&window.session);
            let syncing = Rc::clone(&window.syncing);
            let spin_widget = spin.clone();
            let provider_id = provider_id.to_owned();
            let field_key = field.field_key.clone();
            spin.connect_value_changed(move |_| {
                provider_spin_changed(
                    &syncing,
                    &session,
                    &provider_id,
                    &field_key,
                    spin_widget.value(),
                );
            });
        }
        FieldControls::Text { entry, .. } => {
            let session = Rc::clone(&window.session);
            let syncing = Rc::clone(&window.syncing);
            let entry_widget = entry.clone();
            let provider_id = provider_id.to_owned();
            let field_key = field.field_key.clone();
            entry.connect_changed(move |_| {
                if syncing.get() {
                    return;
                }
                session.change_provider_field(
                    &provider_id,
                    &field_key,
                    &ProviderValue::text(entry_widget.text().as_ref()),
                );
            });
        }
        FieldControls::FilePath { browse, .. } => {
            let window = Rc::clone(window);
            let provider_id = provider_id.to_owned();
            let field_key = field.field_key.clone();
            browse.connect_clicked(move |_| {
                open_file_picker(&window, &provider_id, &field_key);
            });
        }
    }
}

fn open_file_picker(window: &Rc<SettingsWindow>, provider_id: &str, field_key: &str) {
    if !window.session.begin_pick(provider_id, field_key) {
        return;
    }
    window.render();
    let filter = gtk::FileFilter::new();
    filter.add_pattern("*.json");
    filter.add_mime_type("application/json");
    let native = gtk::FileChooserNative::new(
        None,
        Some(&window.widgets.window),
        gtk::FileChooserAction::Open,
        None,
        None,
    );
    native.set_modal(true);
    native.add_filter(&filter);
    let session = Rc::clone(&window.session);
    let holder = Rc::clone(&window.picking_native);
    let provider_id = provider_id.to_owned();
    let field_key = field_key.to_owned();
    native.connect_response(move |dialog, response| {
        let picked = match response {
            gtk::ResponseType::Accept => dialog
                .file()
                .and_then(|file| file.path())
                .map(|path| path.to_string_lossy().into_owned()),
            _ => None,
        };
        *holder.borrow_mut() = None;
        session.finish_pick(&provider_id, &field_key, picked);
        dialog.destroy();
    });
    *window.picking_native.borrow_mut() = Some(native.clone());
    native.show();
}

fn history_state_set(
    syncing: &Cell<bool>,
    session: &Rc<SettingsSession>,
    desired: bool,
) -> glib::Propagation {
    if syncing.get() {
        return glib::Propagation::Proceed;
    }
    session.change_history_enabled(desired);
    glib::Propagation::Proceed
}

fn provider_switch_state_set(
    syncing: &Cell<bool>,
    session: &Rc<SettingsSession>,
    provider_id: &str,
    field_key: &str,
    desired: bool,
) -> glib::Propagation {
    if syncing.get() {
        return glib::Propagation::Proceed;
    }
    session.change_provider_field(provider_id, field_key, &ProviderValue::from(desired));
    glib::Propagation::Proceed
}

fn provider_spin_changed(
    syncing: &Cell<bool>,
    session: &Rc<SettingsSession>,
    provider_id: &str,
    field_key: &str,
    value: f64,
) {
    if syncing.get() {
        return;
    }
    session.change_provider_field(
        provider_id,
        field_key,
        &ProviderValue::from(rounded_milliseconds(value)),
    );
}

#[cfg(test)]
#[path = "wiring_tests.rs"]
mod tests;
