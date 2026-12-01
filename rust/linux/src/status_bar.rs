use gtk::prelude::*;
use gtk::{Align, Box, Label, Spinner};

use crate::a11y::{named_button, named_button_with_expanded, named_label};
use crate::copy;
use crate::widgets::StatusWidgets;

pub fn build_status_bar() -> StatusWidgets {
    let container = Box::new(gtk::Orientation::Vertical, 0);
    let row = Box::new(gtk::Orientation::Horizontal, 8);
    row.set_margin_start(16);
    row.set_margin_end(16);
    row.set_margin_top(8);
    row.set_margin_bottom(8);
    let spinner = Spinner::new();
    spinner.set_valign(Align::Center);
    let error = Label::new(None);
    error.set_ellipsize(gtk::pango::EllipsizeMode::End);
    error.set_hexpand(true);
    error.set_halign(Align::Start);
    error.add_css_class("error");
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
    let retry = named_button(copy::RETRY_LABEL, copy::RETRY_ACCESSIBLE);
    retry.add_css_class("flat");
    let ready = Label::new(Some(copy::READY_LABEL));
    ready.add_css_class("dim-label");
    row.append(&spinner);
    row.append(&error);
    row.append(&toggle_show);
    row.append(&toggle_hide);
    row.append(&retry);
    row.append(&ready);
    let detail_panel = Box::new(gtk::Orientation::Vertical, 8);
    detail_panel.set_margin_start(16);
    detail_panel.set_margin_end(16);
    detail_panel.set_margin_bottom(8);
    let detail = named_label(copy::FULL_ERROR_DETAIL_LABEL);
    detail.set_wrap(true);
    detail.set_selectable(true);
    detail.set_xalign(0.0);
    detail.set_halign(Align::Fill);
    detail.add_css_class("error");
    detail.add_css_class("monospace");
    let copy_detail = named_button(copy::COPY_LABEL, copy::COPY_ERROR_DETAIL_ACCESSIBLE);
    copy_detail.set_halign(Align::End);
    detail_panel.append(&detail);
    detail_panel.append(&copy_detail);
    container.append(&row);
    container.append(&detail_panel);
    StatusWidgets {
        container,
        spinner,
        error,
        toggle_show,
        toggle_hide,
        retry,
        ready,
        detail_panel,
        detail,
        copy_detail,
    }
}
