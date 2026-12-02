use gtk::Builder;
use gtk::prelude::*;

pub(crate) fn escape_xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub(crate) fn markup_failed(class: &str) -> ! {
    eprintln!("accessibility markup failed for {class}");
    std::process::abort();
}

pub(crate) fn build_named<T: IsA<gtk::Widget>>(class: &str, body: &str, accessibility: &str) -> T {
    built_named(class, body, accessibility).0
}

pub(crate) fn built_named<T: IsA<gtk::Widget>>(
    class: &str,
    body: &str,
    accessibility: &str,
) -> (T, Builder) {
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
        return (widget, builder);
    }
    markup_failed(class);
}

pub(crate) fn label_body(visible_label: &str) -> String {
    format!(
        "<child><object class=\"GtkLabel\"><property name=\"label\">{}</property></object></child>",
        escape_xml(visible_label)
    )
}

pub(crate) fn label_property_body(visible_label: &str) -> String {
    format!(
        "<property name=\"label\">{}</property>",
        escape_xml(visible_label)
    )
}

pub(crate) fn label_accessibility(accessible_label: &str) -> String {
    format!(
        "<accessibility><property name=\"label\">{}</property></accessibility>",
        escape_xml(accessible_label)
    )
}

pub(crate) const RELATION_SOURCE_ID: &str = "named-label-source";

fn hidden_label_object(accessible_label: &str) -> String {
    format!(
        "<object class=\"GtkLabel\" id=\"{RELATION_SOURCE_ID}\">\
         <property name=\"visible\">false</property>\
         <property name=\"label\">{}</property></object>",
        escape_xml(accessible_label)
    )
}

pub(crate) fn hidden_label_child(accessible_label: &str) -> String {
    format!(
        "<child type=\"suffix\">{}</child>",
        hidden_label_object(accessible_label)
    )
}

pub(crate) fn relation_accessibility() -> String {
    format!(
        "<accessibility><relation name=\"labelled-by\">{RELATION_SOURCE_ID}</relation></accessibility>"
    )
}

pub(crate) fn label_expanded_accessibility(accessible_label: &str, expanded: bool) -> String {
    let expanded_text = if expanded { "true" } else { "false" };
    format!(
        "<accessibility><property name=\"label\">{}</property>\
         <state name=\"expanded\">{expanded_text}</state></accessibility>",
        escape_xml(accessible_label)
    )
}

pub(crate) fn placeholder_body(placeholder: Option<&str>) -> String {
    placeholder.map_or_else(String::new, |placeholder| {
        format!(
            "<property name=\"placeholder-text\">{}</property>",
            escape_xml(placeholder)
        )
    })
}

pub(crate) fn title_body(title: &str) -> String {
    format!("<property name=\"title\">{}</property>", escape_xml(title))
}

pub(crate) fn role_body(role: &str) -> String {
    format!(
        "<property name=\"accessible-role\">{}</property>",
        escape_xml(role)
    )
}

pub(crate) fn orientation_body(orientation: &str) -> String {
    format!(
        "<property name=\"orientation\">{}</property>",
        escape_xml(orientation)
    )
}

pub(crate) fn label_relation_document(accessible_label: &str) -> String {
    format!(
        "<interface>{}<object class=\"GtkLabel\" id=\"named\">{}</object></interface>",
        hidden_label_object(accessible_label),
        relation_accessibility()
    )
}

#[cfg(test)]
mod tests {
    use super::{
        escape_xml, label_accessibility, label_body, label_property_body, label_relation_document,
    };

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

    #[test]
    fn label_relation_document_declares_the_helper_before_the_relation() {
        let xml = label_relation_document("Error category");
        let helper_at = xml.find("named-label-source");
        let relation_at = xml.find("labelled-by");
        assert!(helper_at.is_some() && relation_at.is_some());
        assert!(
            helper_at < relation_at,
            "the builder resolves a relation against an id that already exists, \
             so the hidden helper must be declared before the labelled-by reference"
        );
        assert!(xml.starts_with("<interface><object class=\"GtkLabel\""));
    }
}
