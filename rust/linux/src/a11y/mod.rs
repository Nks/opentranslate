mod markup;

use gtk::Builder;
use gtk::prelude::*;

use markup::{
    RELATION_SOURCE_ID, build_named, built_named, escape_xml, hidden_label_child,
    label_accessibility, label_body, label_expanded_accessibility, label_property_body,
    label_relation_document, markup_failed, orientation_body, placeholder_body,
    relation_accessibility, role_body, title_body,
};

fn styled_text_button(button: gtk::Button) -> gtk::Button {
    button.add_css_class("text-button");
    button
}

#[must_use]
pub fn named_button_text(button: &gtk::Button) -> String {
    button
        .child()
        .and_downcast::<gtk::Label>()
        .map_or_else(String::new, |label| label.text().into())
}

pub fn set_named_button_text(button: &gtk::Button, visible_text: &str) {
    let Some(label) = button.child().and_downcast::<gtk::Label>() else {
        return;
    };
    if label.text().as_str() != visible_text {
        label.set_label(visible_text);
    }
}

pub fn named_button(visible_label: &str, accessible_label: &str) -> gtk::Button {
    styled_text_button(build_named(
        "GtkButton",
        &label_body(visible_label),
        &label_accessibility(accessible_label),
    ))
}

pub fn named_entry(placeholder: Option<&str>, accessible_label: &str) -> gtk::Entry {
    build_named(
        "GtkEntry",
        &placeholder_body(placeholder),
        &label_accessibility(accessible_label),
    )
}

pub fn named_secret_entry(placeholder: Option<&str>, accessible_label: &str) -> gtk::Entry {
    let body = format!(
        "{}<property name=\"visibility\">false</property>",
        placeholder_body(placeholder)
    );
    build_named("GtkEntry", &body, &label_accessibility(accessible_label))
}

pub fn named_switch(accessible_label: &str) -> gtk::Switch {
    build_named("GtkSwitch", "", &label_accessibility(accessible_label))
}

pub fn named_check_button(visible_label: &str, accessible_label: &str) -> gtk::CheckButton {
    build_named(
        "GtkCheckButton",
        &label_property_body(visible_label),
        &label_accessibility(accessible_label),
    )
}

pub fn named_spin_button(accessible_label: &str) -> gtk::SpinButton {
    build_named("GtkSpinButton", "", &label_accessibility(accessible_label))
}

pub fn named_combo_row(title: &str, accessible_label: &str) -> libadwaita::ComboRow {
    build_named(
        "AdwComboRow",
        &(title_body(title) + &hidden_label_child(accessible_label)),
        &relation_accessibility(),
    )
}

pub fn named_action_row(title: &str, accessible_label: &str) -> libadwaita::ActionRow {
    named_action_row_with_helper(title, accessible_label).0
}

#[must_use]
pub fn named_action_row_with_helper(
    title: &str,
    accessible_label: &str,
) -> (libadwaita::ActionRow, gtk::Label) {
    let (row, builder): (libadwaita::ActionRow, Builder) = built_named(
        "AdwActionRow",
        &(title_body(title) + &hidden_label_child(accessible_label)),
        &relation_accessibility(),
    );
    let Some(source) = builder.object::<gtk::Label>(RELATION_SOURCE_ID) else {
        markup_failed("GtkLabel");
    };
    (row, source)
}

pub fn named_message_dialog(accessible_label: &str) -> gtk::MessageDialog {
    build_named(
        "GtkMessageDialog",
        "",
        &label_accessibility(accessible_label),
    )
}

pub fn named_preferences_group(accessible_label: &str) -> libadwaita::PreferencesGroup {
    build_named(
        "AdwPreferencesGroup",
        "",
        &label_accessibility(accessible_label),
    )
}

pub fn named_status_preferences_group(
    accessible_label: &str,
) -> (gtk::Box, libadwaita::PreferencesGroup) {
    // the status role exposes no author name over AT-SPI, so the group-role container carries it
    let group: libadwaita::PreferencesGroup =
        build_named("AdwPreferencesGroup", &role_body("status"), "");
    let container: gtk::Box = build_named(
        "GtkBox",
        &(role_body("group") + &orientation_body("vertical")),
        &label_accessibility(accessible_label),
    );
    container.append(&group);
    (container, group)
}

pub fn named_button_with_expanded(
    visible_label: &str,
    accessible_label: &str,
    expanded: bool,
) -> gtk::Button {
    let accessibility = label_expanded_accessibility(accessible_label, expanded);
    styled_text_button(build_named(
        "GtkButton",
        &label_body(visible_label),
        &accessibility,
    ))
}

pub fn named_icon_button(icon_name: &str, accessible_label: &str) -> gtk::Button {
    let body = format!(
        "<property name=\"icon-name\">{}</property>",
        escape_xml(icon_name)
    );
    build_named("GtkButton", &body, &label_accessibility(accessible_label))
}

pub fn named_text_view(accessible_label: &str) -> gtk::TextView {
    build_named("GtkTextView", "", &label_accessibility(accessible_label))
}

pub fn named_menu_button(accessible_label: &str) -> gtk::MenuButton {
    build_named("GtkMenuButton", "", &label_accessibility(accessible_label))
}

pub fn named_label(accessible_label: &str) -> gtk::Label {
    named_label_with_source(accessible_label).0
}

#[must_use]
pub fn named_label_with_source(accessible_label: &str) -> (gtk::Label, glib::WeakRef<gtk::Label>) {
    let xml = label_relation_document(accessible_label);
    let builder = Builder::new();
    let label: Option<gtk::Label> = builder
        .add_from_string(&xml)
        .ok()
        .and_then(|()| builder.object::<gtk::Widget>("named"))
        .and_then(|widget| widget.downcast::<gtk::Label>().ok());
    let Some(label) = label else {
        markup_failed("GtkLabel");
    };
    let source = glib::WeakRef::new();
    if let Some(helper) = builder.object::<gtk::Label>(RELATION_SOURCE_ID) {
        source.set(Some(&helper));
        // a GtkLabel cannot hold the hidden relation target itself, so the helper lives as long as the label
        let released = std::cell::RefCell::new(Some(helper));
        label.connect_destroy(move |_| {
            let _released = released.borrow_mut().take();
        });
    }
    (label, source)
}

pub fn named_box(accessible_label: &str) -> gtk::Box {
    build_named(
        "GtkBox",
        &role_body("group"),
        &label_accessibility(accessible_label),
    )
}

pub fn role_only_box(role: &str) -> gtk::Box {
    build_named("GtkBox", &role_body(role), "")
}
