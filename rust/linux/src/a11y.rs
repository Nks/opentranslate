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
