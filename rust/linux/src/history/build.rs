use gtk::prelude::*;
use gtk::{Align, Box, Entry, Label, ListBox, Orientation, PolicyType, ScrolledWindow, Spinner};
use libadwaita::prelude::*;
use libadwaita::{HeaderBar, StatusPage, ToastOverlay};

use crate::a11y::{named_button, named_entry};
use crate::history::copy;

pub struct HistoryWidgets {
    pub window: libadwaita::ApplicationWindow,
    pub clear_all: gtk::Button,
    pub search_entry: Entry,
    pub spinner: Spinner,
    pub error: Label,
    pub empty: StatusPage,
    pub scrolled: ScrolledWindow,
    pub list: ListBox,
}

#[must_use]
pub fn build_history_window(application: &libadwaita::Application) -> HistoryWidgets {
    let window = libadwaita::ApplicationWindow::new(application);
    window.set_title(Some(copy::HISTORY_TITLE));
    window.set_default_size(640, 480);
    window.set_size_request(480, 360);
    let (clear_all, bar) = build_header();
    window.set_titlebar(Some(&bar));

    let search_entry = named_entry(Some(copy::SEARCH_PLACEHOLDER), copy::SEARCH_ACCESSIBLE);
    let search_bar = gtk::SearchBar::new();
    search_bar.set_child(Some(&search_entry));
    search_bar.set_key_capture_widget(Some(&window));
    search_bar.set_search_mode(true);

    let spinner = Spinner::new();
    spinner.set_halign(Align::Center);
    spinner.set_valign(Align::Center);
    spinner.set_vexpand(true);
    spinner.set_margin_top(32);
    spinner.set_margin_bottom(32);

    let error = Label::new(None);
    error.set_wrap(true);
    error.set_selectable(true);
    error.set_xalign(0.0);
    error.set_margin_start(16);
    error.set_margin_end(16);
    error.set_margin_top(16);
    error.add_css_class("error");

    let empty = StatusPage::builder().title(copy::EMPTY_TITLE).build();
    empty.set_vexpand(true);

    let list = ListBox::new();
    list.add_css_class("boxed-list");
    list.set_selection_mode(gtk::SelectionMode::None);
    list.set_margin_start(16);
    list.set_margin_end(16);
    list.set_margin_top(8);
    list.set_margin_bottom(16);
    let scrolled = ScrolledWindow::new();
    scrolled.set_policy(PolicyType::Never, PolicyType::Automatic);
    scrolled.set_vexpand(true);
    scrolled.set_child(Some(&list));

    let content = Box::new(Orientation::Vertical, 0);
    content.append(&search_bar);
    content.append(&spinner);
    content.append(&error);
    content.append(&empty);
    content.append(&scrolled);

    let toasts = ToastOverlay::new();
    toasts.set_child(Some(&content));
    window.set_content(Some(&toasts));

    HistoryWidgets {
        window,
        clear_all,
        search_entry,
        spinner,
        error,
        empty,
        scrolled,
        list,
    }
}

fn build_header() -> (gtk::Button, HeaderBar) {
    let bar = HeaderBar::new();
    let clear_all = named_button(copy::CLEAR_ALL_LABEL, copy::CLEAR_ALL_ACCESSIBLE);
    clear_all.add_css_class("flat");
    clear_all.add_css_class("destructive-action");
    bar.pack_end(&clear_all);
    (clear_all, bar)
}
