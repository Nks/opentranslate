use gtk::prelude::*;
use gtk::{Box, Label, Orientation};
use libadwaita::prelude::*;
use libadwaita::{HeaderBar, StatusPage, ToastOverlay};

use crate::a11y::named_button;
use crate::build::build_banner;
use crate::copy;
use crate::documents::copy as docs_copy;
use crate::documents::sections::{
    build_action, build_capability, build_drop_zone, build_error, build_result,
};
use crate::documents::widgets::{DocumentsHeaderWidgets, DocumentsWidgets};
use crate::picker::Picker;

#[must_use]
pub fn build_documents_window(application: &libadwaita::Application) -> DocumentsWidgets {
    let window = libadwaita::ApplicationWindow::new(application);
    window.set_title(Some(docs_copy::DOCUMENTS_TITLE));
    window.set_default_size(760, 600);
    window.set_size_request(560, 420);
    let (header, bar) = build_header();
    window.set_titlebar(Some(&bar));

    let capability = build_capability();
    let drop_zone = build_drop_zone();
    let action = build_action();
    let result = build_result();
    let error = build_error();

    let workspace = Box::new(Orientation::Vertical, 8);
    workspace.set_vexpand(true);
    workspace.append(&capability.container);
    workspace.append(&drop_zone.container);
    workspace.append(&action.container);
    workspace.append(&result.container);
    workspace.append(&error.root);

    let open_settings = named_button(copy::OPEN_SETTINGS_LABEL, copy::OPEN_SETTINGS_ACCESSIBLE);
    let empty_page = StatusPage::builder()
        .title(copy::EMPTY_HEADING)
        .description(copy::EMPTY_BODY)
        .build();
    empty_page.set_child(Some(&open_settings));

    let banner = build_banner();

    let content = Box::new(Orientation::Vertical, 0);
    content.append(&workspace);
    content.append(&empty_page);
    content.append(&banner.container);

    let toasts = ToastOverlay::new();
    toasts.set_child(Some(&content));
    window.set_content(Some(&toasts));

    DocumentsWidgets {
        window,
        toasts,
        header,
        workspace,
        empty_page,
        open_settings,
        banner,
        capability,
        drop_zone,
        action,
        result,
        error,
    }
}

fn build_header() -> (DocumentsHeaderWidgets, HeaderBar) {
    let bar = HeaderBar::new();
    let provider = Picker::plain(copy::PROVIDER_LABEL);
    let source = Picker::searchable(copy::SOURCE_LABEL, copy::SEARCH_PLACEHOLDER);
    let target = Picker::searchable(copy::TARGET_LABEL, copy::SEARCH_PLACEHOLDER);
    let arrow = Label::new(Some("\u{2192}"));
    arrow.add_css_class("dim-label");
    bar.pack_start(&provider.button);
    bar.pack_start(&source.button);
    bar.pack_start(&arrow);
    bar.pack_start(&target.button);
    (
        DocumentsHeaderWidgets {
            provider,
            source,
            target,
        },
        bar,
    )
}
