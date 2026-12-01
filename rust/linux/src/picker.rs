use std::cell::RefCell;
use std::rc::Rc;

use gtk::prelude::*;
use gtk::{Entry, Label, ListBox, ScrolledWindow};

use crate::a11y::named_menu_button;
use crate::model::language_rows::{PickRow, filtered_rows};

type PickHandler = Rc<dyn Fn(String)>;

#[derive(Default)]
struct PickerModel {
    rows: Vec<PickRow>,
    rendered_payloads: Vec<String>,
    selected: Option<String>,
}

pub struct Picker {
    pub button: gtk::MenuButton,
    search: Option<Entry>,
    list: ListBox,
    model: Rc<RefCell<PickerModel>>,
    on_pick: Rc<RefCell<Option<PickHandler>>>,
}

impl Picker {
    pub fn plain(accessible_label: &str) -> Self {
        Self::build(accessible_label, None)
    }

    pub fn searchable(accessible_label: &str, search_placeholder: &str) -> Self {
        Self::build(accessible_label, Some(search_placeholder))
    }

    fn build(accessible_label: &str, search_placeholder: Option<&str>) -> Self {
        let button = named_menu_button(accessible_label);
        let popover = gtk::Popover::new();
        button.set_popover(Some(&popover));
        let container = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let search = search_placeholder.map(|placeholder| {
            let entry = Entry::new();
            entry.set_placeholder_text(Some(placeholder));
            container.append(&entry);
            entry
        });
        let list = ListBox::new();
        list.set_activate_on_single_click(true);
        let scrolled = ScrolledWindow::new();
        scrolled.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scrolled.set_min_content_height(260);
        scrolled.set_child(Some(&list));
        container.append(&scrolled);
        popover.set_child(Some(&container));
        let model = Rc::new(RefCell::new(PickerModel::default()));
        let on_pick: Rc<RefCell<Option<PickHandler>>> = Rc::new(RefCell::new(None));
        if let Some(entry) = search.as_ref() {
            let model_for_search = Rc::clone(&model);
            let list_for_search = list.clone();
            let entry_for_search = entry.clone();
            entry.connect_changed(move |_| {
                render_list(&list_for_search, &model_for_search, Some(&entry_for_search));
            });
        }
        let model_for_activate = Rc::clone(&model);
        let on_pick_for_activate = Rc::clone(&on_pick);
        let popover_for_activate = popover.clone();
        list.connect_row_activated(move |_list, row| {
            popover_for_activate.popdown();
            let index = usize::try_from(row.index()).unwrap_or(usize::MAX);
            let Some(payload) = model_for_activate
                .borrow()
                .rendered_payloads
                .get(index)
                .cloned()
            else {
                return;
            };
            let Some(handler) = on_pick_for_activate.borrow().clone() else {
                return;
            };
            handler(payload);
        });
        Self {
            button,
            search,
            list,
            model,
            on_pick,
        }
    }

    pub fn set_rows(&self, rows: Vec<PickRow>) {
        self.model.borrow_mut().rows = rows;
        self.render_rows();
    }

    pub fn set_selected_payload(&self, payload: Option<String>) {
        self.model.borrow_mut().selected = payload;
        self.render_rows();
    }

    pub fn set_text(&self, text: &str) {
        self.button.set_label(text);
    }

    pub fn set_enabled(&self, enabled: bool, reason: Option<&str>) {
        self.button.set_sensitive(enabled);
        self.button.set_tooltip_text(reason);
    }

    pub fn on_pick<F>(&self, handler: F)
    where
        F: Fn(String) + 'static,
    {
        *self.on_pick.borrow_mut() = Some(Rc::new(handler));
    }

    fn render_rows(&self) {
        render_list(&self.list, &self.model, self.search.as_ref());
    }
}

fn render_list(list: &ListBox, model: &Rc<RefCell<PickerModel>>, entry: Option<&Entry>) {
    let query = entry.map_or_else(String::new, |entry| entry.text().to_string());
    let visible = {
        let model = model.borrow();
        filtered_rows(&model.rows, &query, model.selected.as_deref())
    };
    model.borrow_mut().rendered_payloads = visible.iter().map(|row| row.payload.clone()).collect();
    while let Some(child) = list.row_at_index(0) {
        list.remove(&child);
    }
    for row in visible {
        list.append(&Label::new(Some(&row.label)));
    }
}
