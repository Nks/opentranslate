use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::deps::{Clock, IdSource};
use crate::error::CoreError;
use crate::history::deps::{RETENTION_30_DAYS_MS, SettingsStore, iso_utc};
use crate::history::store::HistoryStore;
use crate::types::history::{
    HistoryAddRequest, HistoryDeleteRequest, HistoryEntry, HistoryListRequest,
    HistorySearchRequest, HistoryToggleRequest,
};
use crate::types::settings::{AppSettingsPatch, HistoryRetentionMode, SettingsPatch};

const HISTORY_DB_FILE: &str = "history.db";

const UNAVAILABLE_PREFIX: &str =
    "History is unavailable: the history database could not be opened: ";

pub struct HistoryService {
    store: Result<HistoryStore, CoreError>,
    settings: Arc<dyn SettingsStore>,
    clock: Arc<dyn Clock>,
    ids: Arc<dyn IdSource>,
}

impl HistoryService {
    #[must_use]
    pub fn new(
        data_dir: &Path,
        settings: Arc<dyn SettingsStore>,
        clock: Arc<dyn Clock>,
        ids: Arc<dyn IdSource>,
    ) -> Self {
        let db_path = data_dir_path(data_dir);
        let store = HistoryStore::open(&db_path);
        Self {
            store,
            settings,
            clock,
            ids,
        }
    }

    pub fn history_add(
        &self,
        input: &HistoryAddRequest,
    ) -> Result<Option<HistoryEntry>, CoreError> {
        let store = self.ready()?;
        let file = self.settings.load()?;
        if !file.app.history_enabled {
            return Ok(None);
        }
        let id = self.ids.uuid_v4();
        let created_at = self.clock.now_iso();
        store.insert(&id, &created_at, input)?;
        self.apply_retention(store, file.app.history_retention_mode)?;
        Ok(Some(HistoryEntry {
            id,
            source_text: input.source_text.clone(),
            translated_text: input.translated_text.clone(),
            source_language_code: input.source_language_code.clone(),
            target_language_code: input.target_language_code.clone(),
            provider: input.provider.clone(),
            created_at,
        }))
    }

    pub fn history_list(&self, input: &HistoryListRequest) -> Result<Vec<HistoryEntry>, CoreError> {
        self.ready()?.list(input)
    }

    pub fn history_search(
        &self,
        input: &HistorySearchRequest,
    ) -> Result<Vec<HistoryEntry>, CoreError> {
        self.ready()?.search(input)
    }

    pub fn history_delete(&self, input: &HistoryDeleteRequest) -> Result<(), CoreError> {
        self.ready()?.delete_entry(&input.id)
    }

    pub fn history_clear(&self) -> Result<(), CoreError> {
        self.ready()?.clear()
    }

    pub fn history_toggle(&self, input: &HistoryToggleRequest) -> Result<(), CoreError> {
        self.ready()?;
        self.settings.save(&toggle_patch(input.enabled))
    }

    fn ready(&self) -> Result<&HistoryStore, CoreError> {
        self.store
            .as_ref()
            .map_err(|error| unavailable(error.message()))
    }

    fn apply_retention(
        &self,
        store: &HistoryStore,
        mode: HistoryRetentionMode,
    ) -> Result<(), CoreError> {
        match mode {
            HistoryRetentionMode::Forever => Ok(()),
            HistoryRetentionMode::Last30Days => {
                let cutoff = iso_utc(self.clock.now_ms() - RETENTION_30_DAYS_MS);
                store.prune_older_than(&cutoff)
            }
            HistoryRetentionMode::Last100Entries => store.prune_to_first_hundred(),
        }
    }
}

fn data_dir_path(data_dir: &Path) -> PathBuf {
    data_dir.join(HISTORY_DB_FILE)
}

fn unavailable(cause: &str) -> CoreError {
    CoreError::InternalAppError {
        message: format!("{UNAVAILABLE_PREFIX}{cause}"),
    }
}

fn toggle_patch(enabled: bool) -> SettingsPatch {
    SettingsPatch {
        app: Some(AppSettingsPatch {
            history_enabled: Some(enabled),
            ..AppSettingsPatch::default()
        }),
        ..SettingsPatch::default()
    }
}

#[cfg(test)]
mod tests {
    use super::{HistoryService, toggle_patch, unavailable};

    #[test]
    fn service_is_send_and_sync_for_the_shared_core_object() {
        fn assert_sync<T: Send + Sync>() {}
        assert_sync::<HistoryService>();
    }

    #[test]
    fn init_failure_keeps_the_unavailable_text_and_the_cause_in_one_message() {
        let error = unavailable("unable to open database file");
        assert_eq!(error.category_id(), "internal_app_error");
        assert_eq!(
            error.message(),
            "History is unavailable: the history database could not be opened: unable to open database file"
        );
    }

    #[test]
    fn toggle_patch_carries_only_the_boolean_flag() {
        let on = toggle_patch(true);
        let app = on.app.expect("app patch");
        assert_eq!(app.history_enabled, Some(true));
        assert!(app.debounce_ms.is_none());
        assert!(app.shortcuts.is_none());
        assert!(app.advanced.is_none());
        assert!(on.providers.is_empty());
        let off = toggle_patch(false);
        assert_eq!(
            off.app.expect("app patch").history_enabled,
            Some(false),
            "toggle must carry only the flag"
        );
    }
}
