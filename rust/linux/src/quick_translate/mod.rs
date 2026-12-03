pub(crate) mod availability;
pub(crate) mod clipboard;
mod events;
pub(crate) mod key_table;
mod machine;
pub(crate) mod notices;
mod observer;
#[cfg(test)]
mod smoke;
#[cfg(test)]
mod smoke_chord_shots;
#[cfg(test)]
mod smoke_not_applied;
#[cfg(test)]
mod smoke_not_available;

use std::sync::Arc;
use std::sync::Mutex;
use std::sync::OnceLock;
use std::sync::PoisonError;

use opentranslate_core::Core;
use opentranslate_core::CoreEvents;

use availability::ChordAvailability;
use machine::{Action, ChordController};
use notices::NoticeSender;
use observer::ChordObserverHandle;

pub use events::{attach_text_delivery, delivery_channel};

pub struct QuickTranslateRuntime {
    core: Arc<Core>,
    runtime: tokio::runtime::Handle,
    availability: ChordAvailability,
    observer: Mutex<Option<ChordObserverHandle>>,
    notices: NoticeSender,
    controller: Mutex<ChordController>,
}

impl QuickTranslateRuntime {
    #[must_use]
    pub fn new(
        core: Arc<Core>,
        runtime: tokio::runtime::Handle,
        availability: ChordAvailability,
        notices: NoticeSender,
    ) -> Self {
        Self {
            core,
            runtime,
            availability,
            observer: Mutex::new(None),
            notices,
            controller: Mutex::new(ChordController::new()),
        }
    }

    #[must_use]
    pub fn unavailable_note(&self) -> Option<String> {
        self.availability.unavailable_note()
    }

    pub fn apply(&self, accelerator: &str, enabled: bool) {
        let action = self
            .controller
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .decide(accelerator, enabled);
        let outcome = self.attempt(action, accelerator);
        let notice = self
            .controller
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .resolve(action, accelerator, &outcome);
        if let Err(reason) = &outcome {
            eprintln!("quick translate shortcut not applied: {reason}");
        }
        if let Some(notice) = notice
            && self.availability.observer_can_run()
        {
            let _ignored = self.notices.send(notice);
        }
    }

    fn attempt(&self, action: Action, accelerator: &str) -> Result<(), String> {
        match action {
            Action::Ignore => Ok(()),
            Action::Disable => {
                self.stop_observer();
                self.core.set_shortcut(accelerator.to_owned(), false)
            }
            Action::FirstRegister | Action::ReRegister => {
                self.core.set_shortcut(accelerator.to_owned(), true)?;
                self.start_observer_if_idle()
            }
        }
    }

    pub fn shutdown(&self) {
        self.stop_observer();
    }

    fn start_observer_if_idle(&self) -> Result<(), String> {
        if !self.availability.observer_can_run() {
            return Ok(());
        }
        let mut slot = self.observer.lock().unwrap_or_else(PoisonError::into_inner);
        if slot.is_some() {
            return Ok(());
        }
        match observer::start(Arc::clone(&self.core), self.runtime.clone()) {
            Ok(handle) => {
                *slot = Some(handle);
                Ok(())
            }
            Err(reason) => Err(reason),
        }
    }

    fn stop_observer(&self) {
        let mut slot = self.observer.lock().unwrap_or_else(PoisonError::into_inner);
        drop(slot.take());
    }
}

#[derive(Default)]
pub struct ChordShortcutEvents {
    runtime: OnceLock<Arc<QuickTranslateRuntime>>,
    tray: OnceLock<Arc<crate::tray::TrayService>>,
}

impl ChordShortcutEvents {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn attach(&self, runtime: Arc<QuickTranslateRuntime>) -> Result<(), String> {
        self.runtime
            .set(runtime)
            .map_err(|_| "quick translate runtime is already attached".to_owned())
    }

    pub fn attach_tray(&self, service: Arc<crate::tray::TrayService>) -> Result<(), String> {
        self.tray
            .set(service)
            .map_err(|_| "tray service is already attached".to_owned())
    }
}

impl CoreEvents for ChordShortcutEvents {
    fn apply_shortcuts(&self, accelerator: String, enabled: bool) {
        if let Some(runtime) = self.runtime.get() {
            runtime.apply(&accelerator, enabled);
        }
    }

    fn apply_tray(&self, show_tray: bool) {
        if let Some(service) = self.tray.get() {
            service.set_show_tray(show_tray);
        }
    }

    fn apply_close_behavior(&self, _behavior: String) {}
}
