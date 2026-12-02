use gtk::Builder;
use gtk::prelude::*;

fn escape_xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn build_named<T: IsA<gtk::Widget>>(class: &str, body: &str, accessibility: &str) -> T {
    let xml = format!(
        "<interface><object class=\"{class}\" id=\"named\">{body}{accessibility}</object></interface>"
    );
    let builder = Builder::new();
    let built: Option<T> = builder
        .add_from_string(&xml)
        .ok()
        .and_then(|()| builder.object::<gtk::Widget>("named"))
        .and_then(|widget| widget.downcast::<T>().ok());
    if let Some(widget) = built {
        return widget;
    }
    eprintln!("accessibility markup failed for {class}");
    std::process::abort();
}

fn label_body(visible_label: &str) -> String {
    format!(
        "<child><object class=\"GtkLabel\"><property name=\"label\">{}</property></object></child>",
        escape_xml(visible_label)
    )
}

fn label_property_body(visible_label: &str) -> String {
    format!(
        "<property name=\"label\">{}</property>",
        escape_xml(visible_label)
    )
}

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

fn label_accessibility(accessible_label: &str) -> String {
    format!(
        "<accessibility><property name=\"label\">{}</property></accessibility>",
        escape_xml(accessible_label)
    )
}

const RELATION_SOURCE_ID: &str = "named-label-source";

fn hidden_label_child(accessible_label: &str) -> String {
    format!(
        "<child type=\"suffix\"><object class=\"GtkLabel\" id=\"{RELATION_SOURCE_ID}\">\
         <property name=\"visible\">false</property>\
         <property name=\"label\">{}</property></object></child>",
        escape_xml(accessible_label)
    )
}

fn relation_accessibility() -> String {
    format!(
        "<accessibility><relation name=\"labelled-by\">{RELATION_SOURCE_ID}</relation></accessibility>"
    )
}

fn label_expanded_accessibility(accessible_label: &str, expanded: bool) -> String {
    let expanded_text = if expanded { "true" } else { "false" };
    format!(
        "<accessibility><property name=\"label\">{}</property>\
         <state name=\"expanded\">{expanded_text}</state></accessibility>",
        escape_xml(accessible_label)
    )
}

pub fn named_button(visible_label: &str, accessible_label: &str) -> gtk::Button {
    styled_text_button(build_named(
        "GtkButton",
        &label_body(visible_label),
        &label_accessibility(accessible_label),
    ))
}

fn placeholder_body(placeholder: Option<&str>) -> String {
    placeholder.map_or_else(String::new, |placeholder| {
        format!(
            "<property name=\"placeholder-text\">{}</property>",
            escape_xml(placeholder)
        )
    })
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

fn title_body(title: &str) -> String {
    format!("<property name=\"title\">{}</property>", escape_xml(title))
}

pub fn named_combo_row(title: &str, accessible_label: &str) -> libadwaita::ComboRow {
    build_named(
        "AdwComboRow",
        &(title_body(title) + &hidden_label_child(accessible_label)),
        &relation_accessibility(),
    )
}

pub fn named_action_row(title: &str, accessible_label: &str) -> libadwaita::ActionRow {
    build_named(
        "AdwActionRow",
        &(title_body(title) + &hidden_label_child(accessible_label)),
        &relation_accessibility(),
    )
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

pub fn named_status_preferences_group(accessible_label: &str) -> libadwaita::PreferencesGroup {
    build_named(
        "AdwPreferencesGroup",
        &role_body("status"),
        &label_accessibility(accessible_label),
    )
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
    build_named("GtkLabel", "", &label_accessibility(accessible_label))
}

fn role_body(role: &str) -> String {
    format!(
        "<property name=\"accessible-role\">{}</property>",
        escape_xml(role)
    )
}

pub fn named_box(accessible_label: &str) -> gtk::Box {
    build_named("GtkBox", "", &label_accessibility(accessible_label))
}

pub fn role_only_box(role: &str) -> gtk::Box {
    build_named("GtkBox", &role_body(role), "")
}

#[cfg(test)]
mod tests {
    use super::{escape_xml, label_accessibility, label_body, label_property_body};

    #[test]
    fn escape_xml_covers_markup_characters() {
        assert_eq!(
            escape_xml("a & b < c > d \"e\""),
            "a &amp; b &lt; c &gt; d &quot;e&quot;"
        );
    }

    #[test]
    fn escape_xml_passes_the_em_dash_reason_text_through() {
        let reason = crate::copy::NO_LANGUAGES_REASON;
        assert_eq!(escape_xml(reason), reason);
    }

    #[test]
    fn label_body_carries_the_visible_text_on_a_child_label_object() {
        let body = label_body("Test Connection");
        assert!(body.contains("<child><object class=\"GtkLabel\">"));
        assert!(body.contains("<property name=\"label\">Test Connection</property>"));
        assert!(
            !body.starts_with("<property"),
            "the visible text must not come from the button label property, \
             because that property overwrites the accessible name"
        );
    }

    #[test]
    fn label_property_body_keeps_the_check_button_label_on_the_property() {
        let body = label_property_body("Remember this choice");
        assert!(body.starts_with("<property name=\"label\">"));
        assert!(body.contains("Remember this choice"));
        assert!(
            !body.contains("<child>"),
            "GtkCheckButton gained a child widget only in GTK 4.8, above the 4.6 floor"
        );
    }

    #[test]
    fn label_accessibility_carries_the_escaped_accessible_name() {
        let accessibility = label_accessibility("Test \"Google\" & Co connection");
        assert!(accessibility.contains("<accessibility><property name=\"label\">"));
        assert!(accessibility.contains("Test &quot;Google&quot; &amp; Co connection"));
    }
}
