use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{Map, Value};

use crate::deps::{Clock, IdSource};
use crate::error::{CoreError, ErrorParts};
use crate::history::deps::{RETENTION_30_DAYS_MS, SettingsStore, iso_utc};
use crate::history::store::HistoryStore;
use crate::types::history::{
    HistoryAddRequest, HistoryDeleteRequest, HistoryEntry, HistoryListRequest,
    HistorySearchRequest, HistoryToggleRequest,
};
use crate::types::settings::{HistoryRetentionMode, SettingsPatch};

const HISTORY_DB_FILE: &str = "history.db";

const UNAVAILABLE_PREFIX: &str =
    "History is unavailable: the history database could not be opened: ";

pub struct HistoryService {
    store: Result<HistoryStore, String>,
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
        let store = HistoryStore::open(&db_path).map_err(|error| error.to_string());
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
        self.store.as_ref().map_err(|cause| unavailable(cause))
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
    let message = format!("{UNAVAILABLE_PREFIX}{cause}");
    CoreError::Unknown(ErrorParts::with_detail(
        "Error",
        &message,
        UNAVAILABLE_PREFIX,
        cause,
    ))
}

fn toggle_patch(enabled: bool) -> SettingsPatch {
    let mut app = Map::new();
    app.insert("historyEnabled".to_owned(), Value::Bool(enabled));
    SettingsPatch {
        app: Some(Value::Object(app)),
        providers: None,
    }
}

#[cfg(test)]
mod tests {
    use super::{HistoryService, toggle_patch, unavailable};
    use serde_json::json;

    #[test]
    fn service_is_send_and_sync_for_the_shared_core_object() {
        fn assert_sync<T: Send + Sync>() {}
        assert_sync::<HistoryService>();
    }

    #[test]
    fn init_failure_shows_the_plain_unavailable_text_and_hides_the_cause_as_detail() {
        let error = unavailable("unable to open database file");
        assert_eq!(error.category_id(), "unknown");
        assert_eq!(error.error_name(), "Error");
        assert_eq!(
            error.parts().message,
            "History is unavailable: the history database could not be opened: unable to open database file"
        );
        assert_eq!(
            error.parts().app_text,
            "History is unavailable: the history database could not be opened: "
        );
        assert_eq!(
            error.parts().detail.as_deref(),
            Some("unable to open database file")
        );
    }

    #[test]
    fn toggle_patch_carries_only_the_boolean_flag() {
        let on = toggle_patch(true);
        assert_eq!(on.app, Some(json!({ "historyEnabled": true })));
        assert_eq!(on.providers, None);
        let off = toggle_patch(false);
        assert_eq!(off.app, Some(json!({ "historyEnabled": false })));
    }
}
