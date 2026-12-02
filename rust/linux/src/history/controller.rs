use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use gtk::prelude::*;

use super::build::{HistoryWidgets, build_history_window};
use super::flow::{HistoryHost, HistorySession, SEARCH_DEBOUNCE};
use super::port::HistoryPort;
use super::render::{HistoryHandlers, render_history};
use super::state::{HistoryState, ReopenHandler, content_snapshot};
use super::wiring::wire_history;

struct ControllerHost {
    window: Weak<HistoryWindow>,
}

impl ControllerHost {
    fn with_window(&self, action: impl FnOnce(&HistoryWindow)) {
        if let Some(window) = self.window.upgrade() {
            action(&window);
        }
    }
}

impl HistoryHost for ControllerHost {
    fn render(&self) {
        self.with_window(HistoryWindow::render);
    }

    fn schedule_search(&self) -> Option<glib::SourceId> {
        let window = self.window.clone();
        Some(glib::timeout_add_local_once(SEARCH_DEBOUNCE, move || {
            if let Some(window) = window.upgrade() {
                window.session.fire_search();
            }
        }))
    }

    fn cancel_search(&self, id: glib::SourceId) {
        id.remove();
    }
}

pub struct HistoryWindow {
    pub(crate) widgets: HistoryWidgets,
    pub(crate) session: Rc<HistorySession>,
    pub(super) syncing: Rc<Cell<bool>>,
    weak: Weak<HistoryWindow>,
    on_back: Rc<dyn Fn()>,
}

impl HistoryWindow {
    #[must_use]
    pub fn new(
        application: &libadwaita::Application,
        port: Rc<dyn HistoryPort>,
        reopen: ReopenHandler,
        on_back: Rc<dyn Fn()>,
    ) -> Rc<Self> {
        let widgets = build_history_window(application);
        Rc::new_cyclic(|weak| {
            let host: Rc<dyn HistoryHost> = Rc::new(ControllerHost {
                window: weak.clone(),
            });
            let state = Rc::new(RefCell::new(HistoryState::initial()));
            let session = HistorySession::new(port, state, host, reopen);
            Self {
                widgets,
                session,
                syncing: Rc::new(Cell::new(false)),
                weak: weak.clone(),
                on_back,
            }
        })
    }

    pub fn show_window(self: &Rc<Self>) {
        self.widgets.window.present();
        self.session.cancel_timer();
        self.session.load_now();
    }

    pub fn wire_signals(self: &Rc<Self>) {
        wire_history(self);
        self.render();
    }

    pub(crate) fn render(&self) {
        let (content, has_entries) = {
            let state = self.session.state.borrow();
            (content_snapshot(&state), state.has_entries())
        };
        let handlers = self.handlers();
        self.syncing.set(true);
        render_history(&self.widgets, &content, has_entries, &handlers);
        self.syncing.set(false);
    }

    fn handlers(&self) -> HistoryHandlers {
        let session_for_delete = Rc::clone(&self.session);
        let session_for_reopen = Rc::clone(&self.session);
        let window = self.weak.clone();
        HistoryHandlers {
            delete: Rc::new(move |id| session_for_delete.delete_entry(id)),
            reopen: Rc::new(move |entry| {
                session_for_reopen.reopen_entry(entry);
                if let Some(this) = window.upgrade() {
                    this.hide_window();
                }
            }),
        }
    }

    pub(super) fn hide_window(&self) {
        self.widgets.window.set_visible(false);
        (self.on_back)();
    }
}
