//! The single `Core` entry point for the channels of CONTRACT section 3 and
//! the quick-translate and close inputs of section 7, built once from the
//! injected dependencies of section 8: the storage channels plus the
//! provider, language, translation and document channels, with the
//! orchestrator sequencing, the per-provider language cache, the main-side
//! selection, the document selection and last output path, and the
//! quick-translate shortcut state living as this object's state.

#![allow(clippy::module_name_repetitions)]

mod blocking;
mod catalog;
mod deps;
mod document_payload;
mod document_service;
mod documents;
mod events;
mod history;
mod providers;
mod quick_translate;
mod secrets;
mod settings;
mod translation;
mod window_close;

use quick_translate::ShortcutState;
pub use window_close::CloseDecision;

#[cfg(feature = "parity-harness")]
pub use crate::http::parity::{ParityContext, with_parity_call};
pub use deps::CoreDeps;
#[cfg(feature = "parity-harness")]
pub use deps::CoreEndpoints;

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::AtomicU64;

use crate::deps::{Clipboard, Clock, CoreEvents, IdSource, QuickTranslateEvents, Sleeper};
use crate::error::CoreError;
use crate::history::{HistoryService, SettingsStore as HistorySettings};
use crate::providers::{ProviderRegistry, TranslationProvider};
use crate::secrets::{SecretRead, SecretStore, SecretsService};
use crate::settings::{SettingsPlatform, SettingsStore};
use crate::types::languages::Language;
use crate::types::providers::Selection;
use crate::types::settings::CloseBehavior;
use crate::types::translation::SourceLanguageSelection;

use deps::{SharedClock, SharedDataDir};

/// One object owning one settings store, one history service, one secrets
/// service, the provider registry with its active adapter, the language
/// cache, the main-side selection, the document allowlist selection and last
/// output path, the quick-translate shortcut state with its clipboard and
/// event sinks, and the settings-side event sink; every channel is one
/// method on it.
pub struct Core {
    settings: Arc<SettingsStore>,
    history: HistoryService,
    secrets: SecretsService,
    events: Arc<dyn CoreEvents>,
    settings_write_order: Mutex<()>,
    registry: ProviderRegistry,
    vault_read: Arc<dyn SecretRead>,
    clock: Arc<dyn Clock>,
    ids: Arc<dyn IdSource>,
    sleeper: Arc<dyn Sleeper>,
    platform: SettingsPlatform,
    clipboard: Mutex<Option<Arc<dyn Clipboard>>>,
    quick_translate_events: Mutex<Option<Arc<dyn QuickTranslateEvents>>>,
    shortcut_state: Mutex<ShortcutState>,
    applied_close_behavior: Mutex<CloseBehavior>,
    api_base_url_override: Option<String>,
    token_url_override: Option<String>,
    active_adapter: Mutex<Option<Arc<dyn TranslationProvider>>>,
    translate_sequence: AtomicU64,
    current_controller: Mutex<Option<translation::Controller>>,
    language_cache: Mutex<HashMap<String, Vec<Language>>>,
    current_selection: Mutex<Selection>,
    document_selection: Mutex<Option<documents::DocumentSelection>>,
    document_last_output: Mutex<Option<String>>,
}

impl Core {
    /// Builds the services over the injected set: the settings store and the
    /// history service share the caller's clock and data directory, the
    /// history service reads settings through the core's own store, the
    /// provider channels read secrets through the same vault the secrets
    /// channels write, and the document channels stamp their partial file
    /// names from the injected id source.
    ///
    /// # Errors
    /// A provider registry that cannot hold the shipped descriptors; the
    /// builtin set always can.
    pub fn new(deps: CoreDeps) -> Result<Self, CoreError> {
        Self::build(deps, None, None)
    }

    /// `Core::new` with the parity harness's endpoint overrides handed to
    /// the provider adapters (CONTRACT section 8). Exists only under the
    /// `parity-harness` feature, which no UI build enables.
    ///
    /// # Errors
    /// A provider registry that cannot hold the shipped descriptors; the
    /// builtin set always can.
    #[cfg(feature = "parity-harness")]
    pub fn new_with_endpoints(deps: CoreDeps, endpoints: CoreEndpoints) -> Result<Self, CoreError> {
        Self::build(
            deps,
            endpoints.api_base_url_override,
            endpoints.token_url_override,
        )
    }

    fn build(
        deps: CoreDeps,
        api_base_url_override: Option<String>,
        token_url_override: Option<String>,
    ) -> Result<Self, CoreError> {
        let CoreDeps {
            clock,
            ids,
            data_dir,
            vault,
            platform,
            events,
            sleeper,
        } = deps;
        let data_root = data_dir.root();
        let settings = Arc::new(SettingsStore::new(
            Box::new(SharedDataDir(Arc::clone(&data_dir))),
            Box::new(SharedClock(Arc::clone(&clock))),
            platform,
        ));
        let settings_seam: Arc<dyn HistorySettings> = settings.clone();
        let history = HistoryService::new(
            &data_root,
            settings_seam,
            Arc::clone(&clock),
            Arc::clone(&ids),
        );
        let applied_close_behavior = settings
            .settings_get()
            .map_or(CloseBehavior::Ask, |snapshot| snapshot.app.close_behavior);
        let vault = Arc::new(vault);
        Ok(Self {
            settings: Arc::clone(&settings),
            history,
            secrets: SecretsService::new(Arc::clone(&vault) as Arc<dyn SecretStore>),
            events,
            settings_write_order: Mutex::new(()),
            registry: crate::providers::builtin_provider_registry()?,
            vault_read: vault as Arc<dyn SecretRead>,
            clock,
            ids,
            sleeper,
            platform,
            clipboard: Mutex::new(None),
            quick_translate_events: Mutex::new(None),
            shortcut_state: Mutex::new(ShortcutState::default()),
            applied_close_behavior: Mutex::new(applied_close_behavior),
            api_base_url_override,
            token_url_override,
            active_adapter: Mutex::new(None),
            translate_sequence: AtomicU64::new(0),
            current_controller: Mutex::new(None),
            language_cache: Mutex::new(HashMap::new()),
            current_selection: Mutex::new(initial_selection()),
            document_selection: Mutex::new(None),
            document_last_output: Mutex::new(None),
        })
    }
}

fn initial_selection() -> Selection {
    Selection {
        source: SourceLanguageSelection::Auto,
        target: None,
    }
}
