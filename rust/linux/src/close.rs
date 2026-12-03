use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use glib::Propagation;
use gtk::prelude::*;
use opentranslate_core::types::settings::CloseBehavior;
use opentranslate_core::{CloseDecision, Core};

use crate::shortcuts::Handler;
use crate::tray::TrayState;

#[path = "close_gtk.rs"]
mod gtk_actions;

pub(crate) use gtk_actions::GtkCloseActions;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseChoice {
    Hide,
    Quit,
    Cancel,
}

pub type ChoiceCallback = Box<dyn FnMut(CloseChoice, bool)>;

pub type SettleCallback = Box<dyn FnOnce()>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseRequest {
    Proceed,
    Prevent,
    ShowChoices,
}

pub trait CloseDecisionPort: Send + Sync {
    fn decide(&self, is_quitting: bool, tray_active: bool) -> CloseDecision;
}

impl CloseDecisionPort for Core {
    fn decide(&self, is_quitting: bool, tray_active: bool) -> CloseDecision {
        self.window_close_decision(is_quitting, tray_active)
    }
}

pub trait CloseActions {
    fn hide_main_window(&self);
    fn quit_app(&self);
    fn present_choices(&self, on_choice: ChoiceCallback);
    fn persist_close_behavior(&self, behavior: CloseBehavior, on_settled: SettleCallback);
}

pub struct CloseCoordinator {
    source: Arc<dyn CloseDecisionPort>,
    tray: Arc<TrayState>,
    quitting: Arc<AtomicBool>,
    actions: Rc<dyn CloseActions>,
}

impl CloseCoordinator {
    #[must_use]
    pub fn new(
        source: Arc<dyn CloseDecisionPort>,
        tray: Arc<TrayState>,
        quitting: Arc<AtomicBool>,
        actions: Rc<dyn CloseActions>,
    ) -> Rc<Self> {
        Rc::new(Self {
            source,
            tray,
            quitting,
            actions,
        })
    }

    pub fn wire(self: &Rc<Self>, window: &gtk::ApplicationWindow) {
        let coordinator = Rc::clone(self);
        window.connect_close_request(move |_| match coordinator.handle_close_request() {
            CloseRequest::Proceed => Propagation::Proceed,
            CloseRequest::Prevent | CloseRequest::ShowChoices => Propagation::Stop,
        });
    }

    #[must_use]
    pub fn handle_close_request(self: &Rc<Self>) -> CloseRequest {
        let decision = self
            .source
            .decide(self.quitting.load(Ordering::SeqCst), self.tray.is_active());
        match decision {
            CloseDecision::Allow => {
                self.quit();
                CloseRequest::Proceed
            }
            CloseDecision::Hide => {
                self.actions.hide_main_window();
                CloseRequest::Prevent
            }
            CloseDecision::Ask => {
                let weak: Weak<Self> = Rc::downgrade(self);
                self.actions
                    .present_choices(Box::new(move |choice, remember| {
                        if let Some(coordinator) = weak.upgrade() {
                            coordinator.respond_close_choice(choice, remember);
                        }
                    }));
                CloseRequest::ShowChoices
            }
        }
    }

    pub fn respond_close_choice(self: &Rc<Self>, choice: CloseChoice, remember: bool) {
        match choice {
            CloseChoice::Cancel => {}
            CloseChoice::Hide => {
                if remember {
                    self.actions
                        .persist_close_behavior(CloseBehavior::Hide, Box::new(|| {}));
                }
                self.actions.hide_main_window();
            }
            CloseChoice::Quit => {
                if remember {
                    let weak: Weak<Self> = Rc::downgrade(self);
                    self.actions.persist_close_behavior(
                        CloseBehavior::Quit,
                        Box::new(move || {
                            if let Some(coordinator) = weak.upgrade() {
                                coordinator.quit();
                            }
                        }),
                    );
                } else {
                    self.quit();
                }
            }
        }
    }

    pub fn quit(&self) {
        self.mark_quitting();
        self.actions.quit_app();
    }

    pub fn mark_quitting(&self) {
        self.quitting.store(true, Ordering::SeqCst);
    }
}

pub fn quitting_app_quit_handler(
    window: &impl IsA<gtk::Window>,
    quitting: &Arc<AtomicBool>,
) -> Handler {
    let window = window.as_ref().clone();
    let quitting = Arc::clone(quitting);
    Rc::new(move || {
        quitting.store(true, Ordering::SeqCst);
        if let Some(application) = window.application() {
            application.quit();
        }
    })
}

pub(crate) fn install_main_window_shortcuts(
    window: &gtk::ApplicationWindow,
    coordinator: &Rc<CloseCoordinator>,
    on_settings: Handler,
) {
    let coordinator_for_quit = Rc::clone(coordinator);
    let coordinator_for_close = Rc::clone(coordinator);
    crate::shortcuts::Shortcuts::default()
        .with_quit(Rc::new(move || coordinator_for_quit.quit()))
        .with_close(Rc::new(move || {
            let _ignored = coordinator_for_close.handle_close_request();
        }))
        .with_settings(on_settings)
        .install(window);
}

#[cfg(test)]
#[path = "close_choice_tests.rs"]
mod choice_tests;
#[cfg(test)]
#[path = "close_tests.rs"]
mod tests;
