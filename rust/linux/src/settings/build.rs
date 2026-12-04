use gtk::prelude::*;
use gtk::{Align, Label};
use libadwaita::prelude::*;
use libadwaita::{ActionRow, PreferencesGroup, PreferencesPage, PreferencesWindow};

use crate::a11y::{named_spin_button, named_switch};
use crate::settings::copy;
use crate::settings::form::build_provider_form;
use crate::settings::pages::{build_about_page, build_advanced_page, build_shortcuts_page};
use crate::settings::recorder::RecorderModel;
use crate::settings::widgets::{GeneralControls, SettingsWidgets};
use opentranslate_core::types::providers::ProviderDescriptorDto;

const SPIN_UNBOUNDED: f64 = f64::MAX;

const ICON_GENERAL: &str = "preferences-system-symbolic";
const ICON_PROVIDERS: &str = "network-server-symbolic";

#[must_use]
pub fn build_settings_window(
    transient: &impl IsA<gtk::Window>,
    descriptors: &[ProviderDescriptorDto],
    recorder: &RecorderModel,
) -> SettingsWidgets {
    let window = PreferencesWindow::new();
    if let Some(application) = transient.application() {
        window.set_application(Some(&application));
    }
    window.set_title(Some(copy::SETTINGS_TITLE));
    window.set_default_size(760, 620);
    window.set_transient_for(Some(transient));

    let general = build_general_page();
    window.add(&general.page);
    let (
        providers_page,
        providers_read_only,
        providers_save_error,
        providers_empty_group,
        providers,
    ) = build_providers_page(descriptors);
    window.add(&providers_page);
    let shortcuts = build_shortcuts_page(recorder);
    window.add(&shortcuts.page);
    let advanced = build_advanced_page();
    window.add(&advanced.page);
    let about_page = build_about_page();
    window.add(&about_page);

    SettingsWidgets {
        window,
        general,
        providers_page,
        providers_read_only,
        providers_save_error,
        providers_empty_group,
        providers,
        shortcuts,
        advanced,
        #[cfg(test)]
        about_page,
    }
}

fn build_general_page() -> GeneralControls {
    let page = PreferencesPage::new();
    page.set_title(copy::TAB_GENERAL);
    page.set_icon_name(Some(ICON_GENERAL));

    let notes_group = PreferencesGroup::new();
    let read_only_label = status_label();
    read_only_label.add_css_class("error");
    notes_group.add(&read_only_label);
    let save_error_label = status_label();
    save_error_label.add_css_class("error");
    notes_group.add(&save_error_label);
    let tray_note_label = status_label();
    tray_note_label.add_css_class("dim-label");
    notes_group.add(&tray_note_label);
    page.add(&notes_group);

    let fields_group = PreferencesGroup::new();
    let theme_combo = libadwaita::ComboRow::builder()
        .title(copy::THEME_LABEL)
        .build();
    theme_combo.set_model(Some(&gtk::StringList::new(&[
        copy::THEME_SYSTEM,
        copy::THEME_LIGHT,
        copy::THEME_DARK,
    ])));
    theme_combo.set_use_subtitle(true);
    fields_group.add(&theme_combo);

    let (debounce_row, debounce_spin) = build_spin_row(copy::DEBOUNCE_LABEL);
    fields_group.add(&debounce_row);

    let history_row = ActionRow::new();
    history_row.set_title(copy::HISTORY_LABEL);
    let history_switch = named_switch(copy::HISTORY_LABEL);
    history_switch.set_valign(Align::Center);
    history_row.add_suffix(&history_switch);
    history_row.set_activatable_widget(Some(&history_switch));
    fields_group.add(&history_row);

    let retention_combo = libadwaita::ComboRow::builder()
        .title(copy::RETENTION_LABEL)
        .build();
    retention_combo.set_model(Some(&gtk::StringList::new(&[
        copy::RETENTION_FOREVER,
        copy::RETENTION_30_DAYS,
        copy::RETENTION_100_ENTRIES,
    ])));
    retention_combo.set_use_subtitle(true);
    fields_group.add(&retention_combo);

    page.add(&fields_group);

    GeneralControls {
        page,
        read_only_label,
        save_error_label,
        theme_combo,
        debounce_spin,
        history_switch,
        retention_combo,
        tray_note_label,
    }
}

fn build_spin_row(title: &str) -> (ActionRow, gtk::SpinButton) {
    let row = ActionRow::new();
    row.set_title(title);
    let adjustment = gtk::Adjustment::new(0.0, -SPIN_UNBOUNDED, SPIN_UNBOUNDED, 1.0, 10.0, 0.0);
    let spin = named_spin_button(copy::DEBOUNCE_ACCESSIBLE);
    spin.set_adjustment(&adjustment);
    spin.set_numeric(true);
    spin.set_valign(Align::Center);
    row.add_suffix(&spin);
    (row, spin)
}

fn build_providers_page(
    descriptors: &[ProviderDescriptorDto],
) -> (
    PreferencesPage,
    Label,
    Label,
    PreferencesGroup,
    Vec<crate::settings::widgets::ProviderControls>,
) {
    let page = PreferencesPage::new();
    page.set_title(copy::TAB_PROVIDERS);
    page.set_icon_name(Some(ICON_PROVIDERS));

    let notes_group = PreferencesGroup::new();
    let read_only_label = status_label();
    read_only_label.add_css_class("error");
    notes_group.add(&read_only_label);
    let save_error_label = status_label();
    save_error_label.add_css_class("error");
    notes_group.add(&save_error_label);
    page.add(&notes_group);

    let empty_group = PreferencesGroup::new();
    let empty_label = status_label();
    empty_label.add_css_class("dim-label");
    empty_label.set_label(copy::NO_PROVIDERS);
    empty_group.add(&empty_label);
    empty_group.set_visible(false);
    page.add(&empty_group);

    let mut providers = Vec::new();
    for descriptor in descriptors {
        let form = build_provider_form(descriptor);
        page.add(&form.identity_group);
        page.add(&form.general_group);
        page.add(&form.credentials_group);
        page.add(&form.advanced_group);
        page.add(&form.test_group);
        providers.push(form);
    }

    (
        page,
        read_only_label,
        save_error_label,
        empty_group,
        providers,
    )
}

fn status_label() -> Label {
    let label = Label::new(None);
    label.set_wrap(true);
    label.set_selectable(true);
    label.set_xalign(0.0);
    label.set_halign(Align::Start);
    label.set_visible(false);
    label
}
