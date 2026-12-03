use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use opentranslate_core::types::history::HistoryEntry;
use opentranslate_core::{CoreError, ErrorParts};

use super::flow::{HistoryHost, HistorySession, SEARCH_DEBOUNCE};
use super::port::{HistoryPort, ListDone, MutationDone};
use super::state::{HistoryState, ReopenHandler};

#[must_use]
pub fn entry(id: &str, source: &str, translated: &str) -> HistoryEntry {
    HistoryEntry {
        id: id.to_owned(),
        source_text: source.to_owned(),
        translated_text: translated.to_owned(),
        source_language_code: "en".to_owned(),
        target_language_code: "de".to_owned(),
        provider: "libretranslate".to_owned(),
        created_at: "2023-11-14T22:13:20.000Z".to_owned(),
    }
}

#[must_use]
pub fn entry_with_codes(source_code: &str, target_code: &str) -> HistoryEntry {
    let mut made = entry("row", "Hello", "Hallo");
    made.source_language_code = source_code.to_owned();
    made.target_language_code = target_code.to_owned();
    made
}

#[must_use]
pub fn app_error(message: &str) -> CoreError {
    CoreError::InternalAppError(ErrorParts::app("AppError", message))
}

#[derive(Default)]
pub struct FakeHistoryPort {
    pub list_outcomes: RefCell<Vec<Result<Vec<HistoryEntry>, CoreError>>>,
    pub search_outcomes: RefCell<Vec<Result<Vec<HistoryEntry>, CoreError>>>,
    pub delete_outcomes: RefCell<Vec<Result<(), CoreError>>>,
    pub clear_outcomes: RefCell<Vec<Result<(), CoreError>>>,
    pub list_calls: Cell<usize>,
    pub searches: RefCell<Vec<String>>,
    pub deletes: RefCell<Vec<String>>,
    pub clear_calls: Cell<usize>,
}

impl FakeHistoryPort {
    fn next_list(queue: &RefCell<Vec<Result<Vec<HistoryEntry>, CoreError>>>) -> ListOutcome {
        let mut pending = queue.borrow_mut();
        if pending.is_empty() {
            return Ok(Vec::new());
        }
        pending.remove(0)
    }
}

type ListOutcome = Result<Vec<HistoryEntry>, CoreError>;

impl HistoryPort for FakeHistoryPort {
    fn list(&self, done: ListDone) {
        self.list_calls.set(self.list_calls.get() + 1);
        let outcome = Self::next_list(&self.list_outcomes);
        done(outcome);
    }

    fn search(&self, query: String, done: ListDone) {
        self.searches.borrow_mut().push(query);
        let outcome = Self::next_list(&self.search_outcomes);
        done(outcome);
    }

    fn delete(&self, id: String, done: MutationDone) {
        self.deletes.borrow_mut().push(id);
        let outcome = {
            let mut pending = self.delete_outcomes.borrow_mut();
            if pending.is_empty() {
                Ok(())
            } else {
                pending.remove(0)
            }
        };
        done(outcome);
    }

    fn clear(&self, done: MutationDone) {
        self.clear_calls.set(self.clear_calls.get() + 1);
        let outcome = {
            let mut pending = self.clear_outcomes.borrow_mut();
            if pending.is_empty() {
                Ok(())
            } else {
                pending.remove(0)
            }
        };
        done(outcome);
    }
}

#[derive(Default)]
pub struct RecordingHost {
    pub events: RefCell<Vec<String>>,
    pub scheduled: Cell<usize>,
}

impl RecordingHost {
    #[must_use]
    pub fn render_count(&self) -> usize {
        self.events
            .borrow()
            .iter()
            .filter(|event| event.as_str() == "render")
            .count()
    }
}

impl HistoryHost for RecordingHost {
    fn render(&self) {
        self.events.borrow_mut().push("render".to_owned());
    }

    fn schedule_search(&self) -> Option<glib::SourceId> {
        self.scheduled.set(self.scheduled.get() + 1);
        None
    }

    fn cancel_search(&self, _id: glib::SourceId) {}
}

#[derive(Default)]
pub struct RealTimerHost {
    session_slot: RefCell<Weak<HistorySession>>,
    pub scheduled: Cell<usize>,
    pub cancelled: Cell<usize>,
    pub renders: Cell<usize>,
}

impl RealTimerHost {
    fn bind(&self, session: &Rc<HistorySession>) {
        *self.session_slot.borrow_mut() = Rc::downgrade(session);
    }
}

impl HistoryHost for RealTimerHost {
    fn render(&self) {
        self.renders.set(self.renders.get() + 1);
    }

    fn schedule_search(&self) -> Option<glib::SourceId> {
        self.scheduled.set(self.scheduled.get() + 1);
        let session = self.session_slot.borrow().clone();
        Some(glib::timeout_add_local_once(SEARCH_DEBOUNCE, move || {
            if let Some(session) = session.upgrade() {
                session.fire_search();
            }
        }))
    }

    fn cancel_search(&self, id: glib::SourceId) {
        self.cancelled.set(self.cancelled.get() + 1);
        id.remove();
    }
}

pub struct DebounceHarness {
    pub session: Rc<HistorySession>,
    pub state: Rc<RefCell<HistoryState>>,
    pub host: Rc<RealTimerHost>,
    pub port: Rc<FakeHistoryPort>,
}

#[must_use]
pub fn debounce_harness(port: FakeHistoryPort) -> DebounceHarness {
    let state = Rc::new(RefCell::new(HistoryState::initial()));
    let host = Rc::new(RealTimerHost::default());
    let port = Rc::new(port);
    let reopen: ReopenHandler = Rc::new(|_entry| {});
    let session = HistorySession::new(
        Rc::clone(&port) as Rc<dyn HistoryPort>,
        Rc::clone(&state),
        Rc::clone(&host) as Rc<dyn HistoryHost>,
        reopen,
    );
    host.bind(&session);
    DebounceHarness {
        session,
        state,
        host,
        port,
    }
}

pub struct Harness {
    pub session: Rc<HistorySession>,
    pub state: Rc<RefCell<HistoryState>>,
    pub host: Rc<RecordingHost>,
    pub port: Rc<FakeHistoryPort>,
    pub reopens: Rc<RefCell<Vec<HistoryEntry>>>,
}

#[must_use]
pub fn harness(port: FakeHistoryPort) -> Harness {
    harness_with(port, HistoryState::initial())
}

#[must_use]
pub fn harness_with(port: FakeHistoryPort, state: HistoryState) -> Harness {
    let state = Rc::new(RefCell::new(state));
    let host = Rc::new(RecordingHost::default());
    let port = Rc::new(port);
    let reopens = Rc::new(RefCell::new(Vec::new()));
    let reopen_sink = Rc::clone(&reopens);
    let reopen: ReopenHandler = Rc::new(move |entry| reopen_sink.borrow_mut().push(entry));
    let session = HistorySession::new(
        Rc::clone(&port) as Rc<dyn HistoryPort>,
        Rc::clone(&state),
        Rc::clone(&host) as Rc<dyn HistoryHost>,
        reopen,
    );
    Harness {
        session,
        state,
        host,
        port,
        reopens,
    }
}
