use gtk::prelude::*;
use gtk::{Align, Box, Label, Spinner};

use crate::a11y::named_text_button;
use crate::copy;
use crate::widgets::StatusWidgets;

pub fn build_status_bar() -> StatusWidgets {
    let container = Box::new(gtk::Orientation::Vertical, 0);
    let row = Box::new(gtk::Orientation::Horizontal, 6);
    row.set_margin_start(12);
    row.set_margin_end(12);
    row.set_margin_top(6);
    row.set_margin_bottom(6);
    let spinner = Spinner::new();
    spinner.set_valign(Align::Center);
    let error = Label::new(None);
    error.set_ellipsize(gtk::pango::EllipsizeMode::End);
    error.set_hexpand(true);
    error.set_halign(Align::Start);
    error.add_css_class("error");
    let details = gtk::Expander::builder().label(copy::DETAILS_LABEL).build();
    details.set_margin_start(12);
    details.set_margin_end(12);
    details.set_margin_bottom(6);
    details.set_visible(false);
    let retry = gtk::Button::builder().label(copy::RETRY_LABEL).build();
    retry.add_css_class("flat");
    let ready = Label::new(Some(copy::READY_LABEL));
    ready.add_css_class("dim-label");
    row.append(&spinner);
    row.append(&error);
    row.append(&retry);
    row.append(&ready);
    let detail_panel = Box::new(gtk::Orientation::Vertical, 6);
    detail_panel.set_margin_start(12);
    detail_panel.set_margin_end(12);
    detail_panel.set_margin_bottom(6);
    let detail = Label::new(None);
    detail.set_wrap(true);
    detail.set_selectable(true);
    detail.set_xalign(0.0);
    detail.set_halign(Align::Fill);
    detail.add_css_class("error");
    detail.add_css_class("monospace");
    let copy_detail = named_text_button(copy::COPY_LABEL, copy::COPY_ERROR_DETAIL_ACCESSIBLE);
    copy_detail.set_halign(Align::End);
    detail_panel.append(&detail);
    detail_panel.append(&copy_detail);
    details.set_child(Some(&detail_panel));
    container.append(&row);
    container.append(&details);
    StatusWidgets {
        container,
        spinner,
        error,
        details,
        retry,
        ready,
        detail,
        copy_detail,
    }
}

#[cfg(test)]
mod tests {
    use super::build_status_bar;
    use crate::copy;
    use gtk::prelude::*;

    const SMOKE_ENV: &str = "OPENTRANSLATE_SMOKE_DISPLAY";

    #[test]
    fn the_details_expander_sits_below_the_status_row_at_full_width() {
        if std::env::var(SMOKE_ENV).is_err() {
            return;
        }
        gtk::init().expect("display available for the status bar check");
        let status = build_status_bar();
        let row = status
            .container
            .first_child()
            .and_then(|child| child.downcast::<gtk::Box>().ok())
            .expect("the status row is the first child");
        assert_eq!(row.orientation(), gtk::Orientation::Horizontal);
        let expander = row
            .next_sibling()
            .and_then(|child| child.downcast::<gtk::Expander>().ok())
            .expect("the details expander follows the row");
        assert_eq!(expander.parent().as_ref(), Some(status.container.as_ref()));
        assert_eq!(status.details.label().as_deref(), Some(copy::DETAILS_LABEL));
        let mut row_has_expander = false;
        let mut child = row.first_child();
        while let Some(node) = child {
            if node.is::<gtk::Expander>() {
                row_has_expander = true;
            }
            child = node.next_sibling();
        }
        assert!(
            !row_has_expander,
            "the expander must not live inside the row"
        );
    }
}
