use std::rc::Rc;

use gtk::prelude::*;
use gtk::{Align, Box, Label, ListBoxRow, Orientation};
use opentranslate_core::types::history::HistoryEntry;

use crate::a11y::named_button;
use crate::history::build::HistoryWidgets;
use crate::history::copy;
use crate::history::state::{EntryRowSnapshot, HistoryContent};

pub struct HistoryHandlers {
    pub delete: Rc<dyn Fn(String)>,
    pub reopen: Rc<dyn Fn(HistoryEntry)>,
}

pub fn render_history(
    w: &HistoryWidgets,
    content: &HistoryContent,
    has_entries: bool,
    handlers: &HistoryHandlers,
) {
    w.clear_all.set_visible(has_entries);
    let loading = matches!(content, HistoryContent::Loading);
    w.spinner.set_visible(loading);
    w.spinner.set_spinning(loading);

    let error_text = match content {
        HistoryContent::Error(text) => Some(text.clone()),
        _ => None,
    };
    w.error.set_label(error_text.as_deref().unwrap_or(""));
    w.error.set_visible(error_text.is_some());

    let empty_title = match content {
        HistoryContent::Empty => Some(copy::EMPTY_TITLE.to_owned()),
        HistoryContent::NoResults(message) => Some(message.clone()),
        _ => None,
    };
    match &empty_title {
        Some(title) => {
            w.empty.set_title(title);
            w.empty.set_visible(true);
        }
        None => w.empty.set_visible(false),
    }

    let rows: &[EntryRowSnapshot] = match content {
        HistoryContent::List(rows) => rows,
        _ => &[],
    };
    w.scrolled.set_visible(!rows.is_empty());
    while let Some(child) = w.list.row_at_index(0) {
        w.list.remove(&child);
    }
    for row in rows {
        w.list.append(&build_row(row, handlers));
    }
}

fn build_row(snapshot: &EntryRowSnapshot, handlers: &HistoryHandlers) -> ListBoxRow {
    let row = ListBoxRow::new();
    row.set_activatable(false);
    let line = Box::new(Orientation::Horizontal, 12);
    line.set_margin_start(12);
    line.set_margin_end(12);
    line.set_margin_top(10);
    line.set_margin_bottom(10);

    let texts = Box::new(Orientation::Vertical, 2);
    texts.set_hexpand(true);
    let meta = Label::new(Some(&snapshot.meta));
    meta.add_css_class("caption");
    meta.add_css_class("dim-label");
    meta.set_xalign(0.0);
    let source = Label::new(Some(&snapshot.source));
    source.set_ellipsize(gtk::pango::EllipsizeMode::End);
    source.set_xalign(0.0);
    let translated = Label::new(Some(&snapshot.translated));
    translated.add_css_class("dim-label");
    translated.set_ellipsize(gtk::pango::EllipsizeMode::End);
    translated.set_xalign(0.0);
    texts.append(&meta);
    texts.append(&source);
    texts.append(&translated);

    let open = named_button(copy::OPEN_LABEL, copy::OPEN_ACCESSIBLE);
    open.add_css_class("flat");
    open.set_valign(Align::Center);
    let entry_for_open = snapshot.entry.clone();
    let reopen = Rc::clone(&handlers.reopen);
    open.connect_clicked(move |_| reopen(entry_for_open.clone()));

    let delete = named_button(copy::DELETE_LABEL, copy::DELETE_ACCESSIBLE);
    delete.add_css_class("flat");
    delete.add_css_class("destructive-action");
    delete.set_valign(Align::Center);
    let id_for_delete = snapshot.entry.id.clone();
    let delete_handler = Rc::clone(&handlers.delete);
    delete.connect_clicked(move |_| delete_handler(id_for_delete.clone()));

    line.append(&texts);
    line.append(&open);
    line.append(&delete);
    row.set_child(Some(&line));
    row
}
