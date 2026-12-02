pub(crate) mod availability;
pub(crate) mod clipboard;
mod events;
mod key_table;
mod observer;
#[cfg(test)]
mod smoke;

use std::sync::Arc;
use std::sync::Mutex;
use std::sync::OnceLock;
use std::sync::PoisonError;

use opentranslate_core::Core;
use opentranslate_core::CoreEvents;

use availability::ChordAvailability;
use observer::ChordObserverHandle;

pub use events::{attach_text_delivery, delivery_channel};

pub struct QuickTranslateRuntime {
    core: Arc<Core>,
    runtime: tokio::runtime::Handle,
    availability: ChordAvailability,
    observer: Mutex<Option<ChordObserverHandle>>,
}

impl QuickTranslateRuntime {
    #[must_use]
    pub fn new(
        core: Arc<Core>,
        runtime: tokio::runtime::Handle,
        availability: ChordAvailability,
    ) -> Self {
        Self {
            core,
            runtime,
            availability,
            observer: Mutex::new(None),
        }
    }

    #[must_use]
    pub fn unavailable_note(&self) -> Option<String> {
        self.availability.unavailable_note()
    }

    pub fn apply(&self, accelerator: &str, enabled: bool) {
        if let Err(reason) = self.core.set_shortcut(accelerator.to_owned(), enabled) {
            eprintln!("quick translate shortcut not applied: {reason}");
        }
        self.sync_observer(enabled);
    }

    pub fn shutdown(&self) {
        self.sync_observer(false);
    }

    fn sync_observer(&self, enabled: bool) {
        let mut slot = self.observer.lock().unwrap_or_else(PoisonError::into_inner);
        let should_run = enabled && self.availability.observer_can_run();
        if should_run && slot.is_none() {
            match observer::start(Arc::clone(&self.core), self.runtime.clone()) {
                Ok(handle) => {
                    *slot = Some(handle);
                }
                Err(reason) => eprintln!("quick translate key observer unavailable: {reason}"),
            }
        } else if !should_run && slot.is_some() {
            drop(slot.take());
        }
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
