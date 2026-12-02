use gtk::prelude::*;
use gtk::{Align, Box, Image, Label, Orientation, Spinner};
use libadwaita::prelude::*;

use crate::a11y::{
    named_action_row, named_action_row_with_helper, named_box, named_button,
    named_button_with_expanded, named_icon_button, named_label_with_source,
    named_preferences_group, named_status_preferences_group, role_only_box,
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
    let (container, group) = named_status_preferences_group(docs_copy::CAPABILITY_ACCESSIBLE);

    let checking_row = Box::new(Orientation::Horizontal, 8);
    checking_row.set_margin_start(6);
    checking_row.set_margin_top(6);
    let spinner = Spinner::new();
    let checking_label = Label::new(Some(docs_copy::CAPABILITY_CHECKING));
    checking_label.add_css_class("dim-label");
    checking_row.append(&spinner);
    checking_row.append(&checking_label);

    let formats_box = named_box(docs_copy::SUPPORTED_FORMATS_ACCESSIBLE);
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
    let group = named_preferences_group(docs_copy::DROP_ZONE_ACCESSIBLE);
    let (row, name_source) =
        named_action_row_with_helper("", docs_copy::SELECTED_DOCUMENT_ACCESSIBLE);
    let choose = named_button(docs_copy::CHOOSE_LABEL, docs_copy::CHOOSE_ACCESSIBLE);
    choose.add_css_class("flat");
    choose.set_valign(Align::Center);
    row.add_suffix(&choose);
    group.add(&row);
    DropZoneWidgets {
        group,
        row,
        choose,
        name_source,
    }
}

#[must_use]
pub fn build_action() -> ActionWidgets {
    let container = Box::new(Orientation::Vertical, 8);
    container.set_halign(Align::Center);
    container.set_margin_bottom(8);

    let button = named_button(docs_copy::TRANSLATE_LABEL, docs_copy::TRANSLATE_ACCESSIBLE);
    button.add_css_class("suggested-action");
    button.add_css_class("pill");

    let status_row = Box::new(Orientation::Horizontal, 8);
    status_row.set_halign(Align::Center);
    let spinner = Spinner::new();
    let (status_label, status_label_source) =
        named_label_with_source(docs_copy::TRANSLATING_PROGRESS_ACCESSIBLE);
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
        status_label_source,
        reason_label,
    }
}

#[must_use]
pub fn build_result() -> ResultWidgets {
    let group = named_preferences_group(docs_copy::RESULT_ACCESSIBLE);
    let row = named_action_row(docs_copy::RESULT_TITLE, docs_copy::RESULT_ACCESSIBLE);

    let reveal = named_button(
        docs_copy::SHOW_IN_FOLDER_LABEL,
        docs_copy::SHOW_IN_FOLDER_ACCESSIBLE,
    );
    reveal.add_css_class("flat");
    reveal.set_valign(Align::Center);
    let copy_button = named_button(docs_copy::COPY_PATH_LABEL, docs_copy::COPY_PATH_ACCESSIBLE);
    copy_button.add_css_class("flat");
    copy_button.set_valign(Align::Center);
    let copied_button = named_button(copy::COPIED_LABEL, docs_copy::COPY_PATH_ACCESSIBLE);
    copied_button.add_css_class("flat");
    copied_button.set_valign(Align::Center);
    copied_button.set_visible(false);

    row.add_suffix(&reveal);
    row.add_suffix(&copy_button);
    row.add_suffix(&copied_button);
    group.add(&row);
    ResultWidgets {
        group,
        row,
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
    let (category_label, category_label_source) =
        named_label_with_source(docs_copy::ERROR_CATEGORY_ACCESSIBLE);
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
    let (detail_label, detail_label_source) =
        named_label_with_source(copy::FULL_ERROR_DETAIL_LABEL);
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
        category_label_source,
        dismiss,
        toggle_show,
        toggle_hide,
        detail_panel,
        detail_label,
        detail_label_source,
        copy_detail,
    }
}
