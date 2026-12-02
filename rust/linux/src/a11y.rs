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
        "<property name=\"label\">{}</property>",
        escape_xml(visible_label)
    )
}

fn label_accessibility(accessible_label: &str) -> String {
    format!(
        "<accessibility><property name=\"label\">{}</property></accessibility>",
        escape_xml(accessible_label)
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
    build_named(
        "GtkButton",
        &label_body(visible_label),
        &label_accessibility(accessible_label),
    )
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
        &label_body(visible_label),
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
        &title_body(title),
        &label_accessibility(accessible_label),
    )
}

pub fn named_action_row(title: &str, accessible_label: &str) -> libadwaita::ActionRow {
    build_named(
        "AdwActionRow",
        &title_body(title),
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
    build_named("GtkButton", &label_body(visible_label), &accessibility)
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
    use super::escape_xml;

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
}
