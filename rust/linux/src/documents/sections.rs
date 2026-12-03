use gtk::prelude::*;
use gtk::{Align, Box, Image, Label, Orientation, Spinner};
use libadwaita::prelude::*;

use crate::a11y::{
    named_group_box, named_icon_button, named_status_region, named_text_button, role_only_box,
    text_button,
};
use crate::copy;
use crate::documents::copy as docs_copy;
use crate::documents::widgets::{
    ActionWidgets, CapabilityWidgets, DropZoneWidgets, ErrorWidgets, ResultWidgets,
};

const ICON_WARNING: &str = "dialog-warning-symbolic";
const ICON_CLOSE: &str = "window-close-symbolic";

#[must_use]
pub fn build_capability() -> CapabilityWidgets {
    let (container, group) = named_status_region(docs_copy::CAPABILITY_ACCESSIBLE);

    let checking_row = Box::new(Orientation::Horizontal, 8);
    checking_row.set_margin_start(6);
    checking_row.set_margin_top(6);
    let spinner = Spinner::new();
    let checking_label = Label::new(Some(docs_copy::CAPABILITY_CHECKING));
    checking_label.add_css_class("dim-label");
    checking_row.append(&spinner);
    checking_row.append(&checking_label);

    let formats_box = named_group_box(docs_copy::SUPPORTED_FORMATS_ACCESSIBLE);
    formats_box.set_spacing(6);
    formats_box.set_margin_start(6);
    formats_box.set_margin_bottom(6);

    let unavailable_page = libadwaita::StatusPage::builder()
        .icon_name(ICON_WARNING)
        .title("")
        .build();
    unavailable_page.set_vexpand(false);
    unavailable_page.set_margin_top(8);
    unavailable_page.set_margin_bottom(8);

    group.add(&checking_row);
    group.add(&formats_box);
    container.append(&unavailable_page);
    CapabilityWidgets {
        container,
        group,
        checking_row,
        spinner,
        checking_label,
        formats_box,
        unavailable_page,
    }
}

#[must_use]
pub fn build_drop_zone() -> DropZoneWidgets {
    let group = libadwaita::PreferencesGroup::new();
    let hint_row = libadwaita::ActionRow::new();
    let hint_choose = text_button(docs_copy::CHOOSE_LABEL);
    hint_choose.add_css_class("flat");
    hint_choose.set_valign(Align::Center);
    hint_row.add_suffix(&hint_choose);
    let row = libadwaita::ActionRow::builder()
        .title(docs_copy::SELECTED_DOCUMENT_TITLE)
        .build();
    row.set_visible(false);
    let choose = text_button(docs_copy::CHOOSE_LABEL);
    choose.add_css_class("flat");
    choose.set_valign(Align::Center);
    row.add_suffix(&choose);
    group.add(&hint_row);
    group.add(&row);
    DropZoneWidgets {
        group,
        hint_row,
        hint_choose,
        row,
        choose,
    }
}

#[must_use]
pub fn build_action() -> ActionWidgets {
    let container = Box::new(Orientation::Vertical, 8);
    container.set_halign(Align::Center);
    container.set_margin_bottom(8);

    let button = text_button(docs_copy::TRANSLATE_LABEL);
    button.add_css_class("suggested-action");
    button.add_css_class("pill");

    let button_row = Box::new(Orientation::Horizontal, 8);
    button_row.set_halign(Align::Center);
    let target_label = Label::new(None);
    target_label.add_css_class("dim-label");
    target_label.set_valign(Align::Center);
    target_label.set_visible(false);
    button_row.append(&button);
    button_row.append(&target_label);

    let status_row = Box::new(Orientation::Horizontal, 8);
    status_row.set_halign(Align::Center);
    let spinner = Spinner::new();
    let status_label = Label::new(None);
    status_row.append(&spinner);
    status_row.append(&status_label);

    let reason_label = Label::new(None);
    reason_label.add_css_class("dim-label");
    reason_label.set_halign(Align::Center);

    container.append(&button_row);
    container.append(&status_row);
    container.append(&reason_label);
    ActionWidgets {
        container,
        button,
        target_label,
        spinner,
        status_label,
        reason_label,
    }
}

#[must_use]
pub fn build_result() -> ResultWidgets {
    let group = libadwaita::PreferencesGroup::new();
    let row = libadwaita::ActionRow::builder()
        .title(docs_copy::RESULT_TITLE)
        .build();

    let reveal = gtk::Button::builder()
        .label(docs_copy::SHOW_IN_FOLDER_LABEL)
        .build();
    reveal.add_css_class("flat");
    reveal.set_valign(Align::Center);
    let copy_button = text_button(docs_copy::COPY_PATH_LABEL);
    copy_button.add_css_class("flat");
    copy_button.set_valign(Align::Center);
    copy_button.set_visible(false);

    row.add_suffix(&reveal);
    row.add_suffix(&copy_button);
    group.add(&row);
    ResultWidgets {
        group,
        row,
        reveal,
        copy: copy_button,
    }
}

#[derive(Clone, Copy)]
enum ErrorValueStyle {
    Plain,
    SelectableMonospace,
}

fn value_markup(style: ErrorValueStyle) -> &'static str {
    match style {
        ErrorValueStyle::Plain => "",
        ErrorValueStyle::SelectableMonospace => {
            "<property name=\"selectable\">true</property><style><class name=\"monospace\"/></style>"
        }
    }
}

fn captioned_row(caption_text: &str, style: ErrorValueStyle) -> (gtk::ListBox, Label) {
    let document = format!(
        "<interface><object class=\"GtkListBox\" id=\"list\"><property name=\"selection-mode\">none</property><style><class name=\"boxed-list\"/></style><child><object class=\"GtkListBoxRow\" id=\"row\"><accessibility><relation name=\"labelled-by\">caption</relation></accessibility><child><object class=\"GtkBox\"><property name=\"orientation\">vertical</property><property name=\"spacing\">2</property><property name=\"margin-start\">12</property><property name=\"margin-end\">12</property><property name=\"margin-top\">6</property><property name=\"margin-bottom\">6</property><child><object class=\"GtkLabel\" id=\"caption\"><property name=\"label\">{caption}</property><property name=\"xalign\">0</property><property name=\"halign\">start</property><style><class name=\"dim-label\"/></style></object></child><child><object class=\"GtkLabel\" id=\"value\"><property name=\"xalign\">0</property><property name=\"halign\">start</property><property name=\"wrap\">true</property>{value}<accessibility><relation name=\"labelled-by\">caption</relation></accessibility></object></child></object></child></object></child></object></interface>",
        caption = glib::markup_escape_text(caption_text),
        value = value_markup(style),
    );
    let builder = gtk::Builder::new();
    let built: Option<(gtk::ListBox, Label)> =
        builder.add_from_string(&document).ok().and_then(|()| {
            let list = builder.object::<gtk::ListBox>("list")?;
            let value = builder.object::<Label>("value")?;
            Some((list, value))
        });
    if let Some(list_value) = built {
        return list_value;
    }
    glib::g_warning!(
        "opentranslate",
        "captioned row markup failed for {caption_text}"
    );
    captioned_row_fallback(caption_text, style)
}

fn captioned_row_fallback(caption_text: &str, style: ErrorValueStyle) -> (gtk::ListBox, Label) {
    let list = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .build();
    list.add_css_class("boxed-list");
    let row = gtk::ListBoxRow::new();
    let body = Box::new(Orientation::Vertical, 2);
    body.set_margin_start(12);
    body.set_margin_end(12);
    body.set_margin_top(6);
    body.set_margin_bottom(6);
    let caption = Label::new(Some(caption_text));
    caption.add_css_class("dim-label");
    caption.set_xalign(0.0);
    caption.set_halign(Align::Start);
    let value = Label::new(None);
    value.set_xalign(0.0);
    value.set_halign(Align::Start);
    value.set_wrap(true);
    if matches!(style, ErrorValueStyle::SelectableMonospace) {
        value.set_selectable(true);
        value.add_css_class("monospace");
    }
    body.append(&caption);
    body.append(&value);
    row.set_child(Some(&body));
    list.append(&row);
    (list, value)
}

#[must_use]
pub fn build_error() -> ErrorWidgets {
    let root = role_only_box(gtk::AccessibleRole::Alert);
    root.set_orientation(Orientation::Vertical);
    root.set_spacing(6);
    root.add_css_class("frame");
    root.add_css_class("error");
    root.set_margin_start(12);
    root.set_margin_end(12);
    root.set_margin_bottom(16);

    let row = Box::new(Orientation::Horizontal, 8);
    let warning = Image::from_icon_name(ICON_WARNING);
    warning.set_valign(Align::Start);
    let short_label = Label::new(None);
    short_label.set_wrap(true);
    short_label.set_hexpand(true);
    short_label.set_halign(Align::Start);
    short_label.set_xalign(0.0);
    let (category_list, category_value) =
        captioned_row(docs_copy::ERROR_CATEGORY_LABEL, ErrorValueStyle::Plain);
    category_list.set_valign(Align::Center);
    let dismiss = named_icon_button(ICON_CLOSE, copy::DISMISS_LABEL);
    dismiss.add_css_class("flat");
    row.append(&warning);
    row.append(&short_label);
    row.append(&category_list);
    row.append(&dismiss);

    let details = gtk::Expander::builder().label(copy::DETAILS_LABEL).build();
    details.set_visible(false);

    let detail_panel = Box::new(Orientation::Vertical, 8);
    let (detail_list, detail_value) = captioned_row(
        docs_copy::FULL_ERROR_DETAIL_LABEL,
        ErrorValueStyle::SelectableMonospace,
    );
    let copy_detail = named_text_button(copy::COPY_LABEL, docs_copy::COPY_DETAILS_ACCESSIBLE);
    copy_detail.set_halign(Align::End);
    detail_panel.append(&detail_list);
    detail_panel.append(&copy_detail);
    details.set_child(Some(&detail_panel));

    root.append(&row);
    root.append(&details);
    ErrorWidgets {
        root,
        short_label,
        category_value,
        dismiss,
        details,
        detail_value,
        copy_detail,
    }
}
