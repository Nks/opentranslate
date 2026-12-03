use gtk::prelude::*;
use gtk::{Align, Label, MessageType};
use libadwaita::prelude::*;
use libadwaita::{ActionRow, PreferencesGroup, PreferencesPage};

use crate::a11y::{described_text_button, named_message_dialog, named_spin_button, named_switch};
use crate::settings::about::about_lines;
use crate::settings::copy;
use crate::settings::recorder::RecorderModel;
use crate::settings::widgets::{AdvancedControls, ShortcutsControls};

const ICON_SHORTCUTS: &str = "input-keyboard-symbolic";
const ICON_ADVANCED: &str = "applications-system-symbolic";
const ICON_ABOUT: &str = "help-about-symbolic";

#[must_use]
pub fn build_shortcuts_page(recorder: &RecorderModel) -> ShortcutsControls {
    let page = PreferencesPage::new();
    page.set_title(copy::TAB_SHORTCUTS);
    page.set_icon_name(Some(ICON_SHORTCUTS));

    let notes_group = PreferencesGroup::new();
    let read_only_label = status_note();
    notes_group.add(&read_only_label);
    let save_error_label = status_note();
    notes_group.add(&save_error_label);
    page.add(&notes_group);

    let fields_group = PreferencesGroup::new();
    let recorder_row = ActionRow::builder().title(copy::RECORDER_ROW_LABEL).build();
    recorder_row.set_subtitle(copy::RECORDER_HELP);
    let recorder_button = described_text_button(&recorder.button_text(), copy::RECORDER_ROW_LABEL);
    recorder_button.add_css_class("flat");
    recorder_button.set_valign(Align::Center);
    recorder_button.set_focusable(false);
    let side_box = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    side_box.set_valign(Align::Center);
    let cancel_button = gtk::Button::builder()
        .label(copy::CANCEL_RECORDING_LABEL)
        .build();
    cancel_button.add_css_class("flat");
    cancel_button.set_visible(false);
    let clear_button = gtk::Button::builder().label(copy::CLEAR_LABEL).build();
    clear_button.add_css_class("flat");
    clear_button.set_visible(false);
    side_box.append(&cancel_button);
    side_box.append(&clear_button);
    recorder_row.add_suffix(&recorder_button);
    recorder_row.add_suffix(&side_box);
    recorder_row.set_activatable(true);
    let recorder_for_activate = recorder_button.clone();
    recorder_row.connect_activate(move |_| recorder_for_activate.emit_clicked());
    fields_group.add(&recorder_row);

    let enable_row = ActionRow::builder().title(copy::ENABLE_LABEL).build();
    let enabled_switch = named_switch(copy::ENABLE_LABEL);
    enabled_switch.set_valign(Align::Center);
    enable_row.add_suffix(&enabled_switch);
    enable_row.set_activatable_widget(Some(&enabled_switch));
    fields_group.add(&enable_row);
    page.add(&fields_group);

    ShortcutsControls {
        page,
        read_only_label,
        save_error_label,
        recorder_row,
        recorder_button,
        cancel_button,
        clear_button,
        enable_row,
        enabled_switch,
    }
}

#[must_use]
pub fn build_advanced_page() -> AdvancedControls {
    let page = PreferencesPage::new();
    page.set_title(copy::TAB_ADVANCED);
    page.set_icon_name(Some(ICON_ADVANCED));

    let notes_group = PreferencesGroup::new();
    let read_only_label = status_note();
    notes_group.add(&read_only_label);
    let save_error_label = status_note();
    notes_group.add(&save_error_label);
    page.add(&notes_group);

    let timeout_group = PreferencesGroup::new();
    let timeout_row = ActionRow::new();
    timeout_row.set_title(copy::TIMEOUT_LABEL);
    let timeout_spin = named_spin_button(copy::TIMEOUT_ACCESSIBLE);
    timeout_spin.set_adjustment(&gtk::Adjustment::new(
        0.0,
        0.0,
        f64::from(u32::MAX),
        1.0,
        1000.0,
        0.0,
    ));
    timeout_spin.set_numeric(true);
    timeout_spin.set_valign(Align::Center);
    timeout_row.add_suffix(&timeout_spin);
    timeout_group.add(&timeout_row);
    page.add(&timeout_group);

    let reset_group = PreferencesGroup::new();
    reset_group.set_title(copy::RESET_GROUP);
    reset_group.set_description(Some(copy::RESET_HELPER));
    let reset_button = gtk::Button::builder()
        .label(copy::RESET_BUTTON_LABEL)
        .build();
    reset_button.add_css_class("flat");
    reset_button.set_halign(Align::Start);
    reset_group.add(&reset_button);
    page.add(&reset_group);

    AdvancedControls {
        page,
        read_only_label,
        save_error_label,
        timeout_spin,
        reset_button,
    }
}

#[must_use]
pub fn build_about_page() -> PreferencesPage {
    let page = PreferencesPage::new();
    page.set_title(copy::TAB_ABOUT);
    page.set_icon_name(Some(ICON_ABOUT));
    let group = PreferencesGroup::new();
    for line in about_lines(opentranslate_core::version()) {
        let label = Label::new(Some(&line.text));
        label.set_wrap(true);
        label.set_selectable(true);
        label.set_xalign(0.0);
        label.set_halign(Align::Start);
        if !line.css.is_empty() {
            label.add_css_class(line.css);
        }
        group.add(&label);
    }
    page.add(&group);
    page
}

#[must_use]
pub fn build_reset_dialog(
    transient: &libadwaita::PreferencesWindow,
) -> (gtk::MessageDialog, gtk::Button) {
    let dialog = named_message_dialog(copy::RESET_DIALOG_TITLE);
    dialog.set_transient_for(Some(transient));
    dialog.set_modal(true);
    dialog.set_message_type(MessageType::Question);
    dialog.set_text(Some(copy::RESET_DIALOG_TITLE));
    dialog.set_secondary_text(Some(copy::RESET_DIALOG_BODY));
    let cancel = gtk::Button::builder()
        .label(copy::RESET_CANCEL_LABEL)
        .build();
    dialog.add_action_widget(&cancel, gtk::ResponseType::Cancel);
    let confirm = gtk::Button::builder()
        .label(copy::RESET_CONFIRM_LABEL)
        .build();
    confirm.add_css_class("destructive-action");
    dialog.add_action_widget(&confirm, gtk::ResponseType::Ok);
    (dialog, cancel)
}

fn status_note() -> Label {
    let label = Label::new(None);
    label.set_wrap(true);
    label.set_selectable(true);
    label.set_xalign(0.0);
    label.set_halign(Align::Start);
    label.add_css_class("error");
    label.set_visible(false);
    label
}
