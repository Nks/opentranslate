use gtk::prelude::*;

use crate::build::{ICON_EMPTY, ICON_NO_LANGUAGES, ICON_WARNING};
use crate::copy;
use crate::widgets::{EmptyCatalogWidgets, EmptyProviderWidgets, UnavailableWidgets};

pub(crate) fn build_empty_provider() -> EmptyProviderWidgets {
    let open_settings = gtk::Button::builder()
        .label(copy::OPEN_SETTINGS_LABEL)
        .build();
    open_settings.add_css_class("suggested-action");
    let container = libadwaita::StatusPage::builder()
        .icon_name(ICON_EMPTY)
        .title(copy::EMPTY_HEADING)
        .description(copy::EMPTY_BODY)
        .build();
    container.set_child(Some(&open_settings));
    EmptyProviderWidgets {
        container,
        open_settings,
    }
}

pub(crate) fn build_empty_catalog() -> EmptyCatalogWidgets {
    let open_settings = gtk::Button::builder()
        .label(copy::OPEN_SETTINGS_LABEL)
        .build();
    open_settings.add_css_class("suggested-action");
    let container = libadwaita::StatusPage::builder()
        .icon_name(ICON_NO_LANGUAGES)
        .title(copy::EMPTY_CATALOG_HEADING)
        .description(copy::NO_LANGUAGES_REASON)
        .build();
    container.set_child(Some(&open_settings));
    EmptyCatalogWidgets {
        container,
        open_settings,
    }
}

pub(crate) fn build_unavailable() -> UnavailableWidgets {
    let open_settings = gtk::Button::builder()
        .label(copy::OPEN_SETTINGS_LABEL)
        .build();
    open_settings.add_css_class("suggested-action");
    let container = libadwaita::StatusPage::builder()
        .icon_name(ICON_WARNING)
        .title(copy::UNAVAILABLE_HEADING)
        .description("")
        .build();
    container.set_child(Some(&open_settings));
    UnavailableWidgets {
        container,
        open_settings,
    }
}
