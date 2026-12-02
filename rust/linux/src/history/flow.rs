use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use opentranslate_core::types::history::HistoryEntry;
use opentranslate_core::{CoreError, Thrown, format_error_message};

use super::port::{HistoryPort, ListDone, MutationDone};
use super::state::{HistoryState, ReopenHandler};

pub const SEARCH_DEBOUNCE: Duration = Duration::from_millis(300);

pub trait HistoryHost {
    fn render(&self);
    fn schedule_search(&self) -> Option<glib::SourceId>;
    fn cancel_search(&self, id: glib::SourceId);
}

pub struct HistorySession {
    pub port: Rc<dyn HistoryPort>,
    pub state: Rc<RefCell<HistoryState>>,
    pub host: Rc<dyn HistoryHost>,
    pub reopen: ReopenHandler,
    timer: RefCell<Option<glib::SourceId>>,
}

impl HistorySession {
    #[must_use]
    pub fn new(
        port: Rc<dyn HistoryPort>,
        state: Rc<RefCell<HistoryState>>,
        host: Rc<dyn HistoryHost>,
        reopen: ReopenHandler,
    ) -> Rc<Self> {
        Rc::new(Self {
            port,
            state,
            host,
            reopen,
            timer: RefCell::new(None),
        })
    }

    pub fn cancel_timer(&self) {
        let pending = self.timer.borrow_mut().take();
        if let Some(id) = pending {
            self.host.cancel_search(id);
        }
    }

    pub fn fire_search(self: &Rc<Self>) {
        self.forget_fired_timer();
        self.load_now();
    }

    fn forget_fired_timer(&self) {
        *self.timer.borrow_mut() = None;
    }

    pub fn load_now(self: &Rc<Self>) {
        self.cancel_timer();
        self.state.borrow_mut().loading = true;
        self.state.borrow_mut().error = None;
        self.host.render();
        let query = self.state.borrow().search_query.clone();
        let search_active = self.state.borrow().search_active();
        let session = Rc::clone(self);
        let done: ListDone = Box::new(move |outcome| session.finish_load(outcome));
        if search_active {
            self.port.search(query, done);
        } else {
            self.port.list(done);
        }
    }

    fn finish_load(self: &Rc<Self>, outcome: Result<Vec<HistoryEntry>, CoreError>) {
        {
            let mut state = self.state.borrow_mut();
            match outcome {
                Ok(entries) => state.entries = entries,
                Err(error) => state.error = Some(format_error_message(Thrown::Core(&error)).detail),
            }
            state.loading = false;
        }
        self.host.render();
    }

    pub fn on_query(&self, query: String) {
        self.state.borrow_mut().search_query = query;
        self.cancel_timer();
        *self.timer.borrow_mut() = self.host.schedule_search();
    }

    pub fn delete_entry(self: &Rc<Self>, id: String) {
        let session = Rc::clone(self);
        let id_for_done = id.clone();
        let done: MutationDone = Box::new(move |outcome| {
            {
                let mut state = session.state.borrow_mut();
                match outcome {
                    Ok(()) => state.entries.retain(|entry| entry.id != id_for_done),
                    Err(error) => {
                        state.error = Some(format_error_message(Thrown::Core(&error)).detail);
                    }
                }
            }
            session.host.render();
        });
        self.port.delete(id, done);
    }

    pub fn clear_all(self: &Rc<Self>) {
        let session = Rc::clone(self);
        let done: MutationDone = Box::new(move |outcome| {
            {
                let mut state = session.state.borrow_mut();
                match outcome {
                    Ok(()) => state.entries.clear(),
                    Err(error) => {
                        state.error = Some(format_error_message(Thrown::Core(&error)).detail);
                    }
                }
            }
            session.host.render();
        });
        self.port.clear(done);
    }

    pub fn reopen_entry(&self, entry: HistoryEntry) {
        (self.reopen)(entry);
    }
}

#[cfg(test)]
#[path = "flow_tests.rs"]
mod tests;
