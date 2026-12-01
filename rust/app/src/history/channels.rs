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

const UNAVAILABLE_HEAD: &str =
    "History store is unavailable. better-sqlite3 failed to initialise: ";

const UNAVAILABLE_TAIL: &str = ". Reinstall (pnpm install) \u{2014} postinstall rebuilds the native module against the current Electron ABI.";

/// The six history channels wired like today's handler graph: store, settings, clock and ids.
pub struct HistoryService {
    store: Result<HistoryStore, String>,
    settings: Arc<dyn SettingsStore>,
    clock: Arc<dyn Clock>,
    ids: Arc<dyn IdSource>,
}

impl HistoryService {
    /// Opens `history.db` inside the injected data directory once, recording any init
    /// failure exactly like `registerHistoryChannels` does.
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

    /// `history:add`: echoes the stored entry, or None while history is disabled.
    ///
    /// # Errors
    /// Unknown-category errors for store init failure, binding and constraint failures.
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
            source_text: input.source_text.clone().unwrap_or(Value::Null),
            translated_text: input.translated_text.clone().unwrap_or(Value::Null),
            source_language_code: input.source_language_code.clone().unwrap_or(Value::Null),
            target_language_code: input.target_language_code.clone().unwrap_or(Value::Null),
            provider: input.provider.clone().unwrap_or(Value::Null),
            created_at,
        }))
    }

    /// `history:list`: newest first, `limit` defaulting to 50 and `offset` to 0.
    ///
    /// # Errors
    /// Unknown-category errors for store init failure, binding and SQLite failures.
    pub fn history_list(&self, input: &HistoryListRequest) -> Result<Vec<HistoryEntry>, CoreError> {
        self.ready()?.list(input)
    }

    /// `history:search`: raw `LIKE '%<query>%'` with the query coerced to text.
    ///
    /// # Errors
    /// Unknown-category errors for store init failure, binding and SQLite failures.
    pub fn history_search(
        &self,
        input: &HistorySearchRequest,
    ) -> Result<Vec<HistoryEntry>, CoreError> {
        self.ready()?.search(input)
    }

    /// `history:delete`: removes the row; an absent, unknown, or explicitly-null
    /// id binds NULL and is a silent no-op.
    ///
    /// # Errors
    /// Unknown-category errors for store init failure, binding and SQLite failures.
    pub fn history_delete(&self, input: &HistoryDeleteRequest) -> Result<(), CoreError> {
        self.ready()?.delete_entry(input.id.as_ref())
    }

    /// `history:clear`: deletes every row, leaving settings untouched.
    ///
    /// # Errors
    /// Unknown-category errors for store init failure and SQLite failures.
    pub fn history_clear(&self) -> Result<(), CoreError> {
        self.ready()?.clear()
    }

    /// `history:toggle`: writes `historyEnabled` through the settings store only.
    ///
    /// # Errors
    /// The store-init failure, and the settings reject for absent or non-boolean
    /// input: the settings store's own `app.historyEnabled` issue text.
    pub fn history_toggle(&self, input: &HistoryToggleRequest) -> Result<(), CoreError> {
        self.ready()?;
        let Some(enabled) = input.enabled.as_ref() else {
            return Err(history_enabled_undefined());
        };
        self.settings.save(&toggle_patch(enabled))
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
    let message = format!("{UNAVAILABLE_HEAD}{cause}{UNAVAILABLE_TAIL}");
    let app_text = format!("{UNAVAILABLE_HEAD}{UNAVAILABLE_TAIL}");
    CoreError::Unknown(ErrorParts::with_detail("Error", &message, &app_text, cause))
}

fn toggle_patch(enabled: &Value) -> SettingsPatch {
    let mut app = Map::new();
    app.insert("historyEnabled".to_owned(), enabled.clone());
    SettingsPatch {
        app: Some(Value::Object(app)),
        providers: None,
    }
}

fn history_enabled_undefined() -> CoreError {
    let tail = "Invalid input: expected boolean, received undefined";
    let app_text = "Invalid settings update at app.historyEnabled: ";
    CoreError::Unknown(ErrorParts::with_detail(
        "Error",
        &format!("{app_text}{tail}"),
        app_text,
        tail,
    ))
}

#[cfg(test)]
mod tests {
    use super::{HistoryService, history_enabled_undefined, toggle_patch, unavailable};
    use serde_json::{Value, json};

    #[test]
    fn service_is_send_and_sync_for_the_shared_core_object() {
        fn assert_sync<T: Send + Sync>() {}
        assert_sync::<HistoryService>();
    }

    #[test]
    fn init_failure_keeps_app_spans_and_hides_the_cause_as_detail() {
        let error = unavailable("bad native module");
        assert_eq!(error.category_id(), "unknown");
        assert_eq!(error.error_name(), "Error");
        assert_eq!(
            error.parts().message,
            "History store is unavailable. better-sqlite3 failed to initialise: bad native module. \
             Reinstall (pnpm install) \u{2014} postinstall rebuilds the native module against the current Electron ABI."
        );
        assert_eq!(
            error.parts().app_text,
            "History store is unavailable. better-sqlite3 failed to initialise: . \
             Reinstall (pnpm install) \u{2014} postinstall rebuilds the native module against the current Electron ABI."
        );
        assert_eq!(error.parts().detail.as_deref(), Some("bad native module"));
    }

    #[test]
    fn toggle_patch_wraps_the_loose_value_like_handlers_ts() {
        let on = toggle_patch(&json!(true));
        assert_eq!(on.app, Some(json!({ "historyEnabled": true })));
        assert_eq!(on.providers, None);
        let loose = toggle_patch(&json!("yes"));
        assert_eq!(loose.app, Some(json!({ "historyEnabled": "yes" })));
        let nulled = toggle_patch(&Value::Null);
        assert_eq!(nulled.app, Some(json!({ "historyEnabled": Value::Null })));
    }

    #[test]
    fn absent_toggle_reports_the_settings_undefined_issue() {
        let error = history_enabled_undefined();
        assert_eq!(error.category_id(), "unknown");
        assert_eq!(error.error_name(), "Error");
        assert_eq!(
            error.rendered(),
            "[unknown] Error: Invalid settings update at app.historyEnabled: \
             Invalid input: expected boolean, received undefined"
        );
        assert_eq!(
            error.parts().app_text,
            "Invalid settings update at app.historyEnabled: "
        );
        assert_eq!(
            error.parts().detail.as_deref(),
            Some("Invalid input: expected boolean, received undefined")
        );
    }
}
