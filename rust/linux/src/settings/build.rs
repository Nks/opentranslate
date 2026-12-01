use gtk::prelude::*;
use gtk::{Align, Label};
use libadwaita::prelude::*;
use libadwaita::{ActionRow, PreferencesGroup, PreferencesPage, PreferencesWindow};

use crate::a11y::{named_combo_row, named_spin_button, named_switch};
use crate::settings::copy;
use crate::settings::form::build_provider_form;
use crate::settings::widgets::{GeneralControls, SettingsWidgets};
use opentranslate_core::types::providers::ProviderDescriptorDto;

const SPIN_UNBOUNDED: f64 = f64::MAX;

#[must_use]
pub fn build_settings_window(
    transient: &impl IsA<gtk::Window>,
    descriptors: &[ProviderDescriptorDto],
) -> SettingsWidgets {
    let window = PreferencesWindow::new();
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
    window.add(&placeholder_page(
        copy::TAB_SHORTCUTS,
        copy::SHORTCUTS_PLACEHOLDER,
    ));
    window.add(&placeholder_page(
        copy::TAB_ADVANCED,
        copy::ADVANCED_PLACEHOLDER,
    ));
    window.add(&placeholder_page(copy::TAB_ABOUT, copy::ABOUT_PLACEHOLDER));

    SettingsWidgets {
        window,
        general,
        providers_page,
        providers_read_only,
        providers_save_error,
        providers_empty_group,
        providers,
    }
}

fn build_general_page() -> GeneralControls {
    let page = PreferencesPage::new();
    page.set_title(copy::TAB_GENERAL);

    let notes_group = PreferencesGroup::new();
    let read_only_label = status_label();
    read_only_label.add_css_class("error");
    notes_group.add(&read_only_label);
    let save_error_label = status_label();
    save_error_label.add_css_class("error");
    notes_group.add(&save_error_label);
    page.add(&notes_group);

    let fields_group = PreferencesGroup::new();
    let theme_combo = named_combo_row(copy::THEME_LABEL, copy::THEME_LABEL);
    theme_combo.set_model(Some(&gtk::StringList::new(&[
        copy::THEME_SYSTEM,
        copy::THEME_LIGHT,
        copy::THEME_DARK,
    ])));
    fields_group.add(&theme_combo);

    let (debounce_row, debounce_spin) = build_spin_row(copy::DEBOUNCE_LABEL);
    fields_group.add(&debounce_row);

    let history_row = ActionRow::new();
    history_row.set_title(copy::HISTORY_LABEL);
    let history_switch = named_switch(copy::HISTORY_LABEL);
    history_row.add_suffix(&history_switch);
    history_row.set_activatable_widget(Some(&history_switch));
    fields_group.add(&history_row);

    let retention_combo = named_combo_row(copy::RETENTION_LABEL, copy::RETENTION_ACCESSIBLE);
    retention_combo.set_model(Some(&gtk::StringList::new(&[
        copy::RETENTION_FOREVER,
        copy::RETENTION_30_DAYS,
        copy::RETENTION_100_ENTRIES,
    ])));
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
    }
}

fn build_spin_row(title: &str) -> (ActionRow, gtk::SpinButton) {
    let row = ActionRow::new();
    row.set_title(title);
    let adjustment = gtk::Adjustment::new(0.0, -SPIN_UNBOUNDED, SPIN_UNBOUNDED, 1.0, 10.0, 0.0);
    let spin = named_spin_button(copy::DEBOUNCE_ACCESSIBLE);
    spin.set_adjustment(&adjustment);
    spin.set_numeric(true);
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

fn placeholder_page(title: &str, message: &str) -> PreferencesPage {
    let page = PreferencesPage::new();
    page.set_title(title);
    let group = PreferencesGroup::new();
    let label = status_label();
    label.add_css_class("dim-label");
    label.set_label(message);
    group.add(&label);
    page.add(&group);
    page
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
