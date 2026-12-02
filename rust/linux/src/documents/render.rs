use gtk::Label;
use gtk::prelude::*;
use libadwaita::prelude::*;

use crate::a11y::set_named_button_text;
use crate::copy;
use crate::documents::copy as docs_copy;
use crate::documents::state::{
    DocumentsState, category_label, target_label, translate_button_label,
};
use crate::documents::widgets::DocumentsWidgets;
use crate::model::state::UiState;
use crate::render::{PickerHeader, render_picker_header, show_button_pair};

pub fn render_all(w: &DocumentsWidgets, session: &UiState, docs: &DocumentsState) {
    render_picker_header(
        &PickerHeader {
            provider: &w.header.provider,
            source: &w.header.source,
            target: &w.header.target,
        },
        session,
    );
    let configured = session.has_configured_provider();
    w.workspace.set_visible(configured);
    w.empty_page.set_visible(!configured);
    render_banner(w, session);
    if configured {
        let target_code = session.pair.target.as_deref();
        let label = target_label(&session.target_languages(), target_code);
        render_capability(w, docs);
        render_drop_zone(w, docs);
        render_action(w, docs, target_code, label.as_deref());
        render_result(w, docs);
        render_error(w, docs);
    }
}

fn render_banner(w: &DocumentsWidgets, session: &UiState) {
    w.banner
        .container
        .set_visible(session.banner_error.is_some());
    w.banner
        .text
        .set_label(session.banner_error.as_deref().unwrap_or(""));
}

fn render_capability(w: &DocumentsWidgets, docs: &DocumentsState) {
    let checking = docs.checking;
    w.capability.checking_row.set_visible(checking);
    w.capability.spinner.set_visible(checking);
    w.capability.spinner.set_spinning(checking);
    w.capability.checking_label.set_visible(checking);
    let supported = docs.supported();
    let message_visible = !checking && supported;
    let unavailable = !checking && !supported;
    w.capability.group.set_visible(!unavailable);
    if message_visible {
        w.capability
            .group
            .set_description(Some(&docs.status_message()));
    } else {
        w.capability.group.set_description(None);
    }
    let formats = docs.formats();
    w.capability
        .formats_box
        .set_visible(message_visible && !formats.is_empty());
    if message_visible {
        render_format_badges(w, &formats);
    }
    w.capability.unavailable_page.set_visible(unavailable);
    if unavailable {
        w.capability
            .unavailable_page
            .set_title(&docs.status_message());
    }
}

fn render_format_badges(w: &DocumentsWidgets, formats: &[String]) {
    while let Some(child) = w.capability.formats_box.first_child() {
        w.capability.formats_box.remove(&child);
    }
    for format in formats {
        let badge = Label::new(Some(format));
        badge.add_css_class("caption");
        badge.add_css_class("dim-label");
        w.capability.formats_box.append(&badge);
    }
}

fn render_drop_zone(w: &DocumentsWidgets, docs: &DocumentsState) {
    let disabled = !docs.supported() || docs.translating;
    w.drop_zone.choose.set_sensitive(!disabled);
    let has_file = docs.selection.is_some();
    if has_file {
        w.drop_zone.row.set_title(&docs.file_name());
        w.drop_zone.row.set_subtitle(&docs.file_folder());
    } else {
        w.drop_zone.row.set_title(if disabled {
            docs_copy::DROP_DISABLED_HINT
        } else {
            docs_copy::DROP_HINT
        });
        w.drop_zone.row.set_subtitle("");
    }
    w.drop_zone.name_source.set_label(if has_file {
        docs_copy::SELECTED_DOCUMENT_ACCESSIBLE
    } else {
        ""
    });
    set_named_button_text(
        &w.drop_zone.choose,
        if has_file {
            docs_copy::CHOOSE_ANOTHER_LABEL
        } else {
            docs_copy::CHOOSE_LABEL
        },
    );
}

fn render_action(
    w: &DocumentsWidgets,
    docs: &DocumentsState,
    target_code: Option<&str>,
    target_label: Option<&str>,
) {
    set_named_button_text(&w.action.button, &translate_button_label(target_label));
    w.action
        .button
        .set_sensitive(docs.can_translate(target_code));
    w.action.spinner.set_visible(docs.translating);
    w.action.spinner.set_spinning(docs.translating);
    w.action.status_label.set_visible(docs.translating);
    if docs.translating {
        w.action
            .status_label
            .set_label(&docs_copy::status_line(&docs.file_name(), target_label));
    }
    let reason = if docs.translating {
        None
    } else {
        docs.blocked_reason(target_code)
    };
    w.action.reason_label.set_visible(reason.is_some());
    if let Some(reason) = &reason {
        w.action.reason_label.set_label(reason);
    }
}

fn render_result(w: &DocumentsWidgets, docs: &DocumentsState) {
    let has_result = docs.output_path.is_some();
    w.result.group.set_visible(has_result);
    if let Some(path) = &docs.output_path {
        w.result.row.set_subtitle(path);
    }
    if docs.copied_path {
        show_button_pair(&w.result.copy, &w.result.copied, has_result);
    } else {
        show_button_pair(&w.result.copied, &w.result.copy, has_result);
    }
}

fn render_error(w: &DocumentsWidgets, docs: &DocumentsState) {
    let Some(error) = &docs.error else {
        w.error.root.set_visible(false);
        return;
    };
    w.error.root.set_visible(true);
    w.error.short_label.set_label(&error.short);
    w.error
        .category_label
        .set_label(&category_label(&error.category));
    let (hidden, shown) = if docs.details_open {
        (&w.error.toggle_show, &w.error.toggle_hide)
    } else {
        (&w.error.toggle_hide, &w.error.toggle_show)
    };
    show_button_pair(hidden, shown, true);
    w.error.detail_panel.set_visible(docs.details_open);
    w.error.detail_label.set_label(&error.detail);
    set_named_button_text(
        &w.error.copy_detail,
        if docs.copied_detail {
            copy::COPIED_LABEL
        } else {
            copy::COPY_LABEL
        },
    );
}
