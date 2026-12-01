use gtk::prelude::*;
use gtk::{Align, Box, Image, Label, Orientation, Spinner};

use crate::a11y::{
    named_box, named_button, named_button_with_expanded, named_icon_button, named_label,
    named_status_box, role_only_box,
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
    let container = named_status_box(docs_copy::CAPABILITY_ACCESSIBLE);
    container.set_orientation(Orientation::Vertical);
    container.set_spacing(6);
    container.set_halign(Align::Center);
    container.set_margin_top(8);

    let checking_row = Box::new(Orientation::Horizontal, 8);
    checking_row.set_halign(Align::Center);
    let spinner = Spinner::new();
    let checking_label = Label::new(Some(docs_copy::CAPABILITY_CHECKING));
    checking_label.add_css_class("dim-label");
    checking_row.append(&spinner);
    checking_row.append(&checking_label);

    let message_label = Label::new(None);
    message_label.set_wrap(true);
    message_label.set_justify(gtk::Justification::Center);
    message_label.set_halign(Align::Center);

    let formats_box = named_box(docs_copy::SUPPORTED_FORMATS_ACCESSIBLE);
    formats_box.set_spacing(6);
    formats_box.set_halign(Align::Center);

    let unavailable_page = libadwaita::StatusPage::builder()
        .icon_name(ICON_WARNING)
        .title("")
        .build();
    unavailable_page.set_vexpand(false);
    unavailable_page.set_margin_top(8);
    unavailable_page.set_margin_bottom(8);

    container.append(&checking_row);
    container.append(&message_label);
    container.append(&formats_box);
    container.append(&unavailable_page);
    CapabilityWidgets {
        container,
        spinner,
        checking_label,
        message_label,
        formats_box,
        unavailable_page,
    }
}

#[must_use]
pub fn build_drop_zone() -> DropZoneWidgets {
    let container = named_box(docs_copy::DROP_ZONE_ACCESSIBLE);
    container.set_orientation(Orientation::Vertical);
    container.set_spacing(8);
    container.add_css_class("frame");
    container.set_margin_start(32);
    container.set_margin_end(32);
    container.set_margin_top(16);
    container.set_margin_bottom(16);

    let hint = Label::new(Some(docs_copy::DROP_HINT));
    hint.add_css_class("dim-label");
    hint.set_halign(Align::Center);
    let file_name = named_label(docs_copy::SELECTED_DOCUMENT_ACCESSIBLE);
    file_name.set_halign(Align::Center);
    let choose = named_button(docs_copy::CHOOSE_LABEL, docs_copy::CHOOSE_ACCESSIBLE);
    choose.set_halign(Align::Center);

    container.append(&hint);
    container.append(&file_name);
    container.append(&choose);
    DropZoneWidgets {
        container,
        hint,
        file_name,
        choose,
    }
}

#[must_use]
pub fn build_action() -> ActionWidgets {
    let container = Box::new(Orientation::Vertical, 8);
    container.set_halign(Align::Center);
    container.set_margin_bottom(8);

    let button = named_button(docs_copy::TRANSLATE_LABEL, docs_copy::TRANSLATE_ACCESSIBLE);
    button.add_css_class("suggested-action");

    let status_row = Box::new(Orientation::Horizontal, 8);
    status_row.set_halign(Align::Center);
    let spinner = Spinner::new();
    let status_label = named_label(docs_copy::TRANSLATING_PROGRESS_ACCESSIBLE);
    status_row.append(&spinner);
    status_row.append(&status_label);

    let reason_label = Label::new(None);
    reason_label.add_css_class("dim-label");
    reason_label.set_halign(Align::Center);

    container.append(&button);
    container.append(&status_row);
    container.append(&reason_label);
    ActionWidgets {
        container,
        button,
        spinner,
        status_label,
        reason_label,
    }
}

#[must_use]
pub fn build_result() -> ResultWidgets {
    let container = named_box(docs_copy::RESULT_ACCESSIBLE);
    container.set_orientation(Orientation::Vertical);
    container.set_spacing(6);
    container.add_css_class("frame");
    container.set_margin_start(32);
    container.set_margin_end(32);
    container.set_margin_bottom(16);

    let title = Label::new(Some(docs_copy::RESULT_TITLE));
    title.add_css_class("title-4");
    title.set_halign(Align::Center);

    let path_label = Label::new(None);
    path_label.set_wrap(true);
    path_label.set_selectable(true);
    path_label.add_css_class("monospace");
    path_label.add_css_class("caption");
    path_label.set_halign(Align::Center);

    let buttons = Box::new(Orientation::Horizontal, 8);
    buttons.set_halign(Align::Center);
    let reveal = named_button(
        docs_copy::SHOW_IN_FOLDER_LABEL,
        docs_copy::SHOW_IN_FOLDER_ACCESSIBLE,
    );
    reveal.add_css_class("flat");
    let copy_button = named_button(docs_copy::COPY_PATH_LABEL, docs_copy::COPY_PATH_ACCESSIBLE);
    copy_button.add_css_class("flat");
    let copied_button = named_button(copy::COPIED_LABEL, docs_copy::COPY_PATH_ACCESSIBLE);
    copied_button.add_css_class("flat");
    copied_button.set_visible(false);
    buttons.append(&reveal);
    buttons.append(&copy_button);
    buttons.append(&copied_button);

    container.append(&title);
    container.append(&path_label);
    container.append(&buttons);
    ResultWidgets {
        container,
        path_label,
        reveal,
        copy: copy_button,
        copied: copied_button,
    }
}

#[must_use]
pub fn build_error() -> ErrorWidgets {
    let root = role_only_box("alert");
    root.set_orientation(Orientation::Vertical);
    root.set_spacing(6);
    root.add_css_class("frame");
    root.add_css_class("error");
    root.set_margin_start(32);
    root.set_margin_end(32);
    root.set_margin_bottom(16);

    let row = Box::new(Orientation::Horizontal, 8);
    let warning = Image::from_icon_name(ICON_WARNING);
    warning.set_valign(Align::Start);
    let short_label = Label::new(None);
    short_label.set_wrap(true);
    short_label.set_hexpand(true);
    short_label.set_halign(Align::Start);
    short_label.set_xalign(0.0);
    let category_label = named_label(docs_copy::ERROR_CATEGORY_ACCESSIBLE);
    category_label.add_css_class("caption");
    category_label.add_css_class("dim-label");
    category_label.set_valign(Align::Center);
    let dismiss = named_icon_button(ICON_CLOSE, copy::DISMISS_ACCESSIBLE);
    dismiss.add_css_class("flat");
    row.append(&warning);
    row.append(&short_label);
    row.append(&category_label);
    row.append(&dismiss);

    let toggles = Box::new(Orientation::Horizontal, 8);
    let toggle_show = named_button_with_expanded(
        copy::SHOW_DETAILS_LABEL,
        copy::SHOW_DETAILS_ACCESSIBLE,
        false,
    );
    toggle_show.add_css_class("flat");
    let toggle_hide = named_button_with_expanded(
        copy::HIDE_DETAILS_LABEL,
        copy::HIDE_DETAILS_ACCESSIBLE,
        true,
    );
    toggle_hide.add_css_class("flat");
    toggle_hide.set_visible(false);
    toggles.append(&toggle_show);
    toggles.append(&toggle_hide);

    let detail_panel = Box::new(Orientation::Vertical, 8);
    let detail_label = named_label(copy::FULL_ERROR_DETAIL_LABEL);
    detail_label.set_wrap(true);
    detail_label.set_selectable(true);
    detail_label.set_xalign(0.0);
    detail_label.add_css_class("monospace");
    detail_label.add_css_class("caption");
    let copy_detail = named_button(copy::COPY_LABEL, docs_copy::COPY_DETAILS_ACCESSIBLE);
    copy_detail.set_halign(Align::End);
    detail_panel.append(&detail_label);
    detail_panel.append(&copy_detail);

    root.append(&row);
    root.append(&toggles);
    root.append(&detail_panel);
    ErrorWidgets {
        root,
        short_label,
        category_label,
        dismiss,
        toggle_show,
        toggle_hide,
        detail_panel,
        detail_label,
        copy_detail,
    }
}
