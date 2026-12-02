use gtk::prelude::*;
use gtk::{Align, Box, Entry, Label, ListBox, Orientation, PolicyType, ScrolledWindow, Spinner};
use libadwaita::{Clamp, HeaderBar, StatusPage, ToastOverlay};

use crate::a11y::{named_entry, named_icon_button};
use crate::history::copy;

const ICON_TRASH: &str = "user-trash-symbolic";
const ICON_SEARCH: &str = "edit-find-symbolic";

pub struct HistoryWidgets {
    pub window: gtk::ApplicationWindow,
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
    let window = gtk::ApplicationWindow::new(application);
    window.set_title(Some(copy::HISTORY_TITLE));
    window.set_default_size(640, 480);
    window.set_size_request(480, 360);
    let (clear_all, bar) = build_header();
    window.set_titlebar(Some(&bar));

    let search_entry = named_entry(Some(copy::SEARCH_PLACEHOLDER), copy::SEARCH_ACCESSIBLE);
    search_entry.set_icon_from_icon_name(gtk::EntryIconPosition::Primary, Some(ICON_SEARCH));

    let spinner = Spinner::new();
    spinner.set_halign(Align::Center);
    spinner.set_valign(Align::Center);
    spinner.set_vexpand(true);
    spinner.set_margin_top(24);
    spinner.set_margin_bottom(24);

    let error = Label::new(None);
    error.set_wrap(true);
    error.set_selectable(true);
    error.set_xalign(0.0);
    error.set_margin_top(12);
    error.add_css_class("error");

    let empty = StatusPage::builder().title(copy::EMPTY_TITLE).build();
    empty.set_vexpand(true);

    let list = ListBox::new();
    list.add_css_class("boxed-list");
    list.set_valign(Align::Start);
    list.set_selection_mode(gtk::SelectionMode::None);
    let scrolled = ScrolledWindow::new();
    scrolled.set_policy(PolicyType::Never, PolicyType::Automatic);
    scrolled.set_vexpand(true);
    scrolled.set_child(Some(&list));

    let content = Box::new(Orientation::Vertical, 12);
    content.set_margin_start(12);
    content.set_margin_end(12);
    content.set_margin_top(12);
    content.set_margin_bottom(12);
    content.append(&search_entry);
    content.append(&spinner);
    content.append(&error);
    content.append(&empty);
    content.append(&scrolled);

    let clamp = Clamp::new();
    clamp.set_maximum_size(600);
    clamp.set_vexpand(true);
    clamp.set_child(Some(&content));

    let toasts = ToastOverlay::new();
    toasts.set_child(Some(&clamp));
    window.set_child(Some(&toasts));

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
    let clear_all = named_icon_button(ICON_TRASH, copy::CLEAR_ALL_ACCESSIBLE);
    clear_all.set_tooltip_text(Some(copy::CLEAR_ALL_LABEL));
    clear_all.add_css_class("flat");
    bar.pack_end(&clear_all);
    (clear_all, bar)
}
