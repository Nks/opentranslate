use gtk::prelude::*;

const ACCESSIBILITY_LOG_DOMAIN: &str = "opentranslate";
const NAMED_OBJECT_ID: &str = "named-accessible";

fn accessibility_label_body(accessible_label: &str) -> String {
    format!(
        "<property name=\"label\">{}</property>",
        glib::markup_escape_text(accessible_label)
    )
}

fn named_widget<T>(plain: impl FnOnce() -> T, accessible_label: &str, extra_body: &str) -> T
where
    T: IsA<gtk::Widget> + IsA<glib::Object> + glib::prelude::StaticType,
{
    build_named_widget(
        plain,
        &accessibility_label_body(accessible_label),
        extra_body,
    )
}

fn build_named_widget<T>(plain: impl FnOnce() -> T, accessibility_body: &str, extra_body: &str) -> T
where
    T: IsA<gtk::Widget> + IsA<glib::Object> + glib::prelude::StaticType,
{
    let class = T::static_type().name();
    let document = format!(
        "<interface><object class=\"{class}\" id=\"{NAMED_OBJECT_ID}\">{extra_body}<accessibility>{accessibility_body}</accessibility></object></interface>",
    );
    let builder = gtk::Builder::new();
    let built: Option<T> = builder
        .add_from_string(&document)
        .ok()
        .and_then(|()| builder.object::<T>(NAMED_OBJECT_ID));
    if let Some(widget) = built {
        return widget;
    }
    glib::g_warning!(
        ACCESSIBILITY_LOG_DOMAIN,
        "accessible name markup failed for {class}"
    );
    plain()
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

#[must_use]
pub fn text_button(visible_label: &str) -> gtk::Button {
    let button = gtk::Button::builder().label(visible_label).build();
    button.add_css_class("text-button");
    button
}

#[must_use]
pub fn named_text_button(visible_label: &str, accessible_label: &str) -> gtk::Button {
    let escaped_label = glib::markup_escape_text(visible_label);
    let button = named_widget(
        || gtk::Button::builder().label(visible_label).build(),
        accessible_label,
        &format!(
            "<child><object class=\"GtkLabel\"><property name=\"label\">{escaped_label}</property></object></child>"
        ),
    );
    button.add_css_class("text-button");
    button
}

#[must_use]
pub fn described_text_button(visible_label: &str, accessible_description: &str) -> gtk::Button {
    let escaped_label = glib::markup_escape_text(visible_label);
    let button = build_named_widget(
        || text_button(visible_label),
        &format!(
            "<property name=\"description\">{}</property>",
            glib::markup_escape_text(accessible_description)
        ),
        &format!(
            "<child><object class=\"GtkLabel\"><property name=\"label\">{escaped_label}</property></object></child>"
        ),
    );
    button.add_css_class("text-button");
    button
}

#[must_use]
pub fn named_message_dialog(accessible_label: &str) -> gtk::MessageDialog {
    named_widget(
        || gtk::MessageDialog::builder().build(),
        accessible_label,
        "",
    )
}

#[must_use]
pub fn named_icon_button(icon_name: &str, accessible_label: &str) -> gtk::Button {
    let escaped_icon = glib::markup_escape_text(icon_name);
    named_widget(
        || gtk::Button::builder().icon_name(icon_name).build(),
        accessible_label,
        &format!("<property name=\"icon-name\">{escaped_icon}</property>"),
    )
}

#[must_use]
pub fn named_entry(placeholder: Option<&str>, accessible_label: &str) -> gtk::Entry {
    let entry = named_widget(gtk::Entry::new, accessible_label, "");
    if let Some(placeholder) = placeholder {
        entry.set_placeholder_text(Some(placeholder));
    }
    entry
}

#[must_use]
pub fn named_secret_entry(placeholder: Option<&str>, accessible_label: &str) -> gtk::Entry {
    let entry = named_entry(placeholder, accessible_label);
    entry.set_visibility(false);
    entry
}

#[must_use]
pub fn named_text_view(accessible_label: &str) -> gtk::TextView {
    named_widget(gtk::TextView::new, accessible_label, "")
}

#[must_use]
pub fn named_menu_button(accessible_label: &str) -> gtk::MenuButton {
    named_widget(gtk::MenuButton::new, accessible_label, "")
}

#[must_use]
pub fn named_switch(accessible_label: &str) -> gtk::Switch {
    named_widget(gtk::Switch::new, accessible_label, "")
}

#[must_use]
pub fn named_spin_button(accessible_label: &str) -> gtk::SpinButton {
    named_widget(|| gtk::SpinButton::builder().build(), accessible_label, "")
}

#[must_use]
pub fn named_group_box(accessible_label: &str) -> gtk::Box {
    named_widget(
        || {
            gtk::Box::builder()
                .accessible_role(gtk::AccessibleRole::Group)
                .build()
        },
        accessible_label,
        "<property name=\"accessible-role\">group</property>",
    )
}

#[must_use]
pub fn named_status_region(accessible_label: &str) -> (gtk::Box, libadwaita::PreferencesGroup) {
    let container: gtk::Box = named_widget(
        || {
            gtk::Box::builder()
                .accessible_role(gtk::AccessibleRole::Group)
                .build()
        },
        accessible_label,
        "<property name=\"accessible-role\">group</property><property name=\"orientation\">vertical</property>",
    );
    let group = libadwaita::PreferencesGroup::builder()
        .accessible_role(gtk::AccessibleRole::Status)
        .build();
    container.append(&group);
    (container, group)
}

#[must_use]
pub fn role_only_box(role: gtk::AccessibleRole) -> gtk::Box {
    gtk::Box::builder().accessible_role(role).build()
}

#[cfg(test)]
mod tests {
    use super::{named_text_button, text_button};
    use gtk::prelude::*;

    const SMOKE_ENV: &str = "OPENTRANSLATE_SMOKE_DISPLAY";

    fn has_text_button_class(button: &gtk::Button) -> bool {
        button
            .css_classes()
            .iter()
            .any(|class| class.as_str() == "text-button")
    }

    fn label_text(button: &gtk::Button) -> String {
        button
            .child()
            .and_downcast::<gtk::Label>()
            .expect("button carries its label")
            .text()
            .into()
    }

    #[test]
    fn both_text_button_builders_keep_the_label_and_the_text_button_style() {
        if std::env::var(SMOKE_ENV).is_err() {
            return;
        }
        gtk::init().expect("display available for the button check");
        let plain = text_button("Open");
        assert!(has_text_button_class(&plain));
        assert_eq!(label_text(&plain), "Open");
        let named = named_text_button("Copy", "Copy error detail");
        assert!(has_text_button_class(&named));
        assert_eq!(label_text(&named), "Copy");
    }
}
