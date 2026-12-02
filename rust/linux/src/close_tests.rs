use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

use opentranslate_core::CloseDecision;
use opentranslate_core::types::settings::CloseBehavior;

use super::{
    ChoiceCallback, CloseActions, CloseCoordinator, CloseDecisionPort, CloseRequest, SettleCallback,
};
use crate::tray::TrayState;

pub(super) struct FakeSource {
    decision: Mutex<CloseDecision>,
    pub(super) seen: Mutex<Vec<(bool, bool)>>,
}

impl FakeSource {
    pub(super) fn new(decision: CloseDecision) -> Arc<Self> {
        Arc::new(Self {
            decision: Mutex::new(decision),
            seen: Mutex::new(Vec::new()),
        })
    }
}

impl CloseDecisionPort for FakeSource {
    fn decide(&self, is_quitting: bool, tray_active: bool) -> CloseDecision {
        self.seen
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push((is_quitting, tray_active));
        if is_quitting {
            return CloseDecision::Allow;
        }
        *self
            .decision
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

pub(super) struct FakeActions {
    pub(super) events: RefCell<Vec<String>>,
    pub(super) presenter: Cell<bool>,
    pub(super) callback: RefCell<Option<ChoiceCallback>>,
    pub(super) settled: RefCell<Option<SettleCallback>>,
}

impl FakeActions {
    pub(super) fn new() -> Rc<Self> {
        Rc::new(Self {
            events: RefCell::new(Vec::new()),
            presenter: Cell::new(false),
            callback: RefCell::new(None),
            settled: RefCell::new(None),
        })
    }

    pub(super) fn recorded(&self) -> Vec<String> {
        self.events.borrow().clone()
    }

    pub(super) fn release_write(&self) {
        let taken = self.settled.borrow_mut().take();
        if let Some(on_settled) = taken {
            on_settled();
        }
    }
}

impl CloseActions for FakeActions {
    fn hide_main_window(&self) {
        self.events.borrow_mut().push("hide".to_owned());
    }

    fn quit_app(&self) {
        self.events.borrow_mut().push("quit".to_owned());
    }

    fn present_choices(&self, on_choice: ChoiceCallback) {
        self.presenter.set(true);
        self.events.borrow_mut().push("present".to_owned());
        *self.callback.borrow_mut() = Some(on_choice);
    }

    fn persist_close_behavior(&self, behavior: CloseBehavior, on_settled: SettleCallback) {
        let name = match behavior {
            CloseBehavior::Ask => "ask",
            CloseBehavior::Hide => "hide",
            CloseBehavior::Quit => "quit",
        };
        self.events.borrow_mut().push(format!("persist:{name}"));
        *self.settled.borrow_mut() = Some(on_settled);
    }
}

pub(super) fn active_tray_state() -> Arc<TrayState> {
    let state = Arc::new(TrayState::new());
    state.set_show_tray(true);
    state.set_registered(true);
    state
}

pub(super) fn inactive_tray_state() -> Arc<TrayState> {
    let state = Arc::new(TrayState::new());
    state.set_show_tray(true);
    state
}

pub(super) fn coordinator(
    source: Arc<FakeSource>,
    tray: Arc<TrayState>,
    actions: &Rc<FakeActions>,
) -> (Rc<CloseCoordinator>, Arc<AtomicBool>) {
    let quitting = Arc::new(AtomicBool::new(false));
    let coordinator = CloseCoordinator::new(
        source,
        tray,
        Arc::clone(&quitting),
        Rc::clone(actions) as Rc<dyn CloseActions>,
    );
    (coordinator, quitting)
}

#[test]
fn allow_decision_quits_the_application_and_proceeds() {
    let source = FakeSource::new(CloseDecision::Allow);
    let actions = FakeActions::new();
    let (coordinator, quitting) = coordinator(Arc::clone(&source), active_tray_state(), &actions);
    assert_eq!(
        coordinator.handle_close_request(),
        CloseRequest::Proceed,
        "Allow lets the close through"
    );
    assert_eq!(
        *source
            .seen
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
        vec![(false, true)],
        "the decision sees is_quitting false and tray_active true"
    );
    assert_eq!(
        actions.recorded(),
        vec!["quit".to_owned()],
        "Allow ends the application the way the tray Quit does, so an opened History or Documents window cannot keep the app alive"
    );
    assert!(
        quitting.load(std::sync::atomic::Ordering::SeqCst),
        "Allow marks the app quitting before it ends"
    );
}

#[test]
fn tray_inactive_close_passes_a_false_tray_state() {
    let source = FakeSource::new(CloseDecision::Allow);
    let actions = FakeActions::new();
    let (coordinator, _quitting) =
        coordinator(Arc::clone(&source), inactive_tray_state(), &actions);
    assert_eq!(coordinator.handle_close_request(), CloseRequest::Proceed);
    assert_eq!(
        *source
            .seen
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
        vec![(false, false)],
        "the core is asked with tray_active false when no host is registered"
    );
}

#[test]
fn quitting_close_never_presents_and_carries_the_flag_to_the_core() {
    let source = FakeSource::new(CloseDecision::Allow);
    let actions = FakeActions::new();
    let (coordinator, quitting) = coordinator(Arc::clone(&source), active_tray_state(), &actions);
    quitting.store(true, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(coordinator.handle_close_request(), CloseRequest::Proceed);
    assert_eq!(
        *source
            .seen
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
        vec![(true, true)]
    );
    assert!(!actions.presenter.get(), "a quitting close does not ask");
}

#[test]
fn hide_decision_hides_the_window_and_prevents_the_close() {
    let source = FakeSource::new(CloseDecision::Hide);
    let actions = FakeActions::new();
    let (coordinator, _quitting) = coordinator(Arc::clone(&source), active_tray_state(), &actions);
    assert_eq!(
        coordinator.handle_close_request(),
        CloseRequest::Prevent,
        "the window must not close on Hide"
    );
    assert_eq!(actions.recorded(), vec!["hide".to_owned()]);
}

#[test]
fn ask_decision_presents_the_dialog_and_prevents_the_close() {
    let source = FakeSource::new(CloseDecision::Ask);
    let actions = FakeActions::new();
    let (coordinator, _quitting) = coordinator(Arc::clone(&source), active_tray_state(), &actions);
    assert_eq!(
        coordinator.handle_close_request(),
        CloseRequest::ShowChoices
    );
    assert_eq!(actions.recorded(), vec!["present".to_owned()]);
    assert!(
        actions.callback.borrow().is_some(),
        "the presenter received a callback"
    );
}

#[test]
fn tray_quit_marks_quitting_before_quitting() {
    let source = FakeSource::new(CloseDecision::Ask);
    let actions = FakeActions::new();
    let (coordinator, quitting) = coordinator(Arc::clone(&source), active_tray_state(), &actions);
    coordinator.quit();
    assert!(quitting.load(std::sync::atomic::Ordering::SeqCst));
    assert_eq!(actions.recorded(), vec!["quit".to_owned()]);
}
