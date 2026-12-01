//! The single `Core` entry point for the storage channels of CONTRACT
//! section 3, built once from the injected dependencies of section 8.

#![allow(clippy::module_name_repetitions)]

mod deps;
mod events;
mod history;
mod secrets;
mod settings;

pub use deps::CoreDeps;

use std::sync::Arc;
use std::sync::Mutex;

use crate::deps::CoreEvents;
use crate::history::{HistoryService, SettingsStore as HistorySettings};
use crate::secrets::SecretsService;
use crate::settings::SettingsStore;

use deps::{SharedClock, SharedDataDir};

/// One object owning one settings store, one history service, one secrets
/// service and the settings-side event sink; every storage channel is one
/// method on it.
pub struct Core {
    settings: Arc<SettingsStore>,
    history: HistoryService,
    secrets: SecretsService,
    events: Arc<dyn CoreEvents>,
    settings_write_order: Mutex<()>,
}

impl Core {
    /// Builds the services over the injected set: the settings store and the
    /// history service share the caller's clock and data directory, and the
    /// history service reads settings through the core's own store.
    #[must_use]
    pub fn new(deps: CoreDeps) -> Self {
        let CoreDeps {
            clock,
            ids,
            data_dir,
            vault,
            platform,
            events,
        } = deps;
        let data_root = data_dir.root();
        let settings = Arc::new(SettingsStore::new(
            Box::new(SharedDataDir(Arc::clone(&data_dir))),
            Box::new(SharedClock(Arc::clone(&clock))),
            platform,
        ));
        let settings_seam: Arc<dyn HistorySettings> = settings.clone();
        let history = HistoryService::new(&data_root, settings_seam, clock, ids);
        Self {
            settings,
            history,
            secrets: SecretsService::new(Arc::new(vault)),
            events,
            settings_write_order: Mutex::new(()),
        }
    }
}
