use std::rc::Rc;

use gtk::prelude::*;

use crate::history::controller::HistoryWindow;
use crate::shortcuts::{Shortcuts, quit_handler};

pub(super) fn wire_history(window: &Rc<HistoryWindow>) {
    let this = Rc::clone(window);
    window.widgets.window.connect_close_request(move |_| {
        this.hide_window();
        glib::Propagation::Stop
    });
    let session = Rc::clone(&window.session);
    let syncing = Rc::clone(&window.syncing);
    let entry = window.widgets.search_entry.clone();
    window.widgets.search_entry.connect_changed(move |_| {
        if syncing.get() {
            return;
        }
        session.on_query(entry.text().to_string());
    });
    let session = Rc::clone(&window.session);
    window
        .widgets
        .clear_all
        .connect_clicked(move |_| session.clear_all());
    wire_shortcuts(window);
}

fn wire_shortcuts(window: &Rc<HistoryWindow>) {
    let close_window = Rc::clone(window);
    let search_entry = window.widgets.search_entry.clone();
    Shortcuts::default()
        .with_quit(quit_handler(&window.widgets.window))
        .with_close(Rc::new(move || close_window.hide_window()))
        .with_search(Rc::new(move || {
            search_entry.grab_focus();
        }))
        .install(&window.widgets.window);
}
