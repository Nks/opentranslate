use std::path::Path;
use std::sync::{Mutex, MutexGuard};

use rusqlite::types::ValueRef;
use rusqlite::{Connection, ToSql, named_params};

use crate::data_file::{ensure_private_dir, ensure_private_file};
use crate::error::CoreError;
use crate::types::history::{
    HistoryAddRequest, HistoryEntry, HistoryListRequest, HistorySearchRequest,
};

const SCHEMA_SQL: &str = r"
CREATE TABLE IF NOT EXISTS history (
  id              TEXT PRIMARY KEY,
  source_text     TEXT NOT NULL,
  translated_text TEXT NOT NULL,
  source_lang     TEXT NOT NULL,
  target_lang     TEXT NOT NULL,
  provider        TEXT NOT NULL,
  created_at      TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_history_created ON history (created_at DESC);
";

const LIST_SQL: &str = "SELECT id, source_text, translated_text, source_lang, target_lang, provider, created_at \
     FROM history ORDER BY created_at DESC, rowid DESC LIMIT :limit OFFSET :offset";

const SEARCH_SQL: &str = "SELECT id, source_text, translated_text, source_lang, target_lang, provider, created_at \
     FROM history WHERE source_text LIKE :pattern ESCAPE '\\' \
     OR translated_text LIKE :pattern ESCAPE '\\' \
     ORDER BY created_at DESC, rowid DESC LIMIT :limit";

const INSERT_SQL: &str = r"
    INSERT INTO history (id, source_text, translated_text, source_lang, target_lang, provider, created_at)
    VALUES (:id, :source_text, :translated_text, :source_lang, :target_lang, :provider, :created_at)
  ";

const DELETE_SQL: &str = "DELETE FROM history WHERE id = :id";

const CLEAR_SQL: &str = "DELETE FROM history";

const PRUNE_OLD_SQL: &str = "DELETE FROM history WHERE created_at < :cutoff";

const PRUNE_EXCESS_SQL: &str = "DELETE FROM history WHERE id NOT IN (SELECT id FROM history ORDER BY created_at DESC, rowid DESC LIMIT :keep)";

const DEFAULT_LIMIT: u32 = 50;

const DEFAULT_OFFSET: u32 = 0;

const READ_PREFIX: &str = "History could not be read: ";

const SAVE_PREFIX: &str = "History could not be saved: ";

pub(crate) struct HistoryStore {
    conn: Mutex<Connection>,
}

impl HistoryStore {
    pub(crate) fn open(path: &Path) -> Result<Self, CoreError> {
        if let Some(folder) = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        {
            ensure_private_dir(folder).map_err(open_cause)?;
        }
        ensure_private_file(path).map_err(open_cause)?;
        let conn = Connection::open(path).map_err(open_cause)?;
        conn.pragma_update(None, "journal_mode", "WAL")
            .map_err(open_cause)?;
        conn.execute_batch(SCHEMA_SQL).map_err(open_cause)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    pub(crate) fn insert(
        &self,
        id: &str,
        created_at: &str,
        input: &HistoryAddRequest,
    ) -> Result<(), CoreError> {
        self.execute(
            INSERT_SQL,
            named_params! {
                ":id": id,
                ":source_text": input.source_text,
                ":translated_text": input.translated_text,
                ":source_lang": input.source_language_code,
                ":target_lang": input.target_language_code,
                ":provider": input.provider,
                ":created_at": created_at,
            },
        )
    }

    pub(crate) fn list(&self, input: &HistoryListRequest) -> Result<Vec<HistoryEntry>, CoreError> {
        let limit = input.limit.unwrap_or(DEFAULT_LIMIT);
        let offset = input.offset.unwrap_or(DEFAULT_OFFSET);
        self.query(
            LIST_SQL,
            named_params! {
                ":limit": limit,
                ":offset": offset,
            },
        )
    }

    pub(crate) fn search(
        &self,
        input: &HistorySearchRequest,
    ) -> Result<Vec<HistoryEntry>, CoreError> {
        let pattern = search_pattern(&input.query);
        let limit = input.limit.unwrap_or(DEFAULT_LIMIT);
        self.query(
            SEARCH_SQL,
            named_params! {
                ":pattern": pattern,
                ":limit": limit,
            },
        )
    }

    pub(crate) fn delete_entry(&self, id: &str) -> Result<(), CoreError> {
        self.execute(DELETE_SQL, named_params! { ":id": id })
    }

    pub(crate) fn clear(&self) -> Result<(), CoreError> {
        self.execute(CLEAR_SQL, named_params! {})
    }

    pub(crate) fn prune_older_than(&self, cutoff: &str) -> Result<(), CoreError> {
        self.execute(PRUNE_OLD_SQL, named_params! { ":cutoff": cutoff })
    }

    pub(crate) fn prune_to_first_hundred(&self) -> Result<(), CoreError> {
        self.execute(PRUNE_EXCESS_SQL, named_params! { ":keep": 100u32 })
    }

    fn lock(&self) -> Result<MutexGuard<'_, Connection>, CoreError> {
        self.conn.lock().map_err(|_| CoreError::InternalAppError {
            message: "History store connection lock is poisoned.".to_owned(),
        })
    }

    fn execute(&self, sql: &str, values: &[(&str, &dyn ToSql)]) -> Result<(), CoreError> {
        self.lock()?
            .execute(sql, values)
            .map_err(|error| statement_error(SAVE_PREFIX, &error.to_string()))?;
        Ok(())
    }

    fn query(
        &self,
        sql: &str,
        values: &[(&str, &dyn ToSql)],
    ) -> Result<Vec<HistoryEntry>, CoreError> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare(sql)
            .map_err(|error| statement_error(READ_PREFIX, &error.to_string()))?;
        let rows = statement
            .query_map(values, map_row)
            .map_err(|error| statement_error(READ_PREFIX, &error.to_string()))?
            .collect::<Result<Vec<HistoryEntry>, rusqlite::Error>>()
            .map_err(|error| statement_error(READ_PREFIX, &error.to_string()))?;
        Ok(rows)
    }
}

fn statement_error(prefix: &str, cause: &str) -> CoreError {
    CoreError::InternalAppError {
        message: format!("{prefix}{cause}"),
    }
}

fn open_cause(cause: impl std::fmt::Display) -> CoreError {
    CoreError::InternalAppError {
        message: cause.to_string(),
    }
}

fn search_pattern(query: &str) -> String {
    let mut pattern = String::from("%");
    for character in query.chars() {
        if matches!(character, '\\' | '%' | '_') {
            pattern.push('\\');
        }
        pattern.push(character);
    }
    pattern.push('%');
    pattern
}

fn map_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<HistoryEntry> {
    Ok(HistoryEntry {
        id: column_text(row, "id")?,
        source_text: column_text(row, "source_text")?,
        translated_text: column_text(row, "translated_text")?,
        source_language_code: column_text(row, "source_lang")?,
        target_language_code: column_text(row, "target_lang")?,
        provider: column_text(row, "provider")?,
        created_at: column_text(row, "created_at")?,
    })
}

fn column_text(row: &rusqlite::Row<'_>, column: &str) -> rusqlite::Result<String> {
    Ok(match row.get_ref(column)? {
        ValueRef::Null => String::new(),
        ValueRef::Integer(number) => number.to_string(),
        ValueRef::Real(double) => double.to_string(),
        ValueRef::Text(bytes) | ValueRef::Blob(bytes) => {
            String::from_utf8_lossy(bytes).into_owned()
        }
    })
}

#[cfg(test)]
mod tests {
    use super::{HistoryStore, search_pattern};

    #[test]
    fn search_pattern_escapes_like_wildcards_as_plain_characters() {
        assert_eq!(search_pattern("world"), "%world%");
        assert_eq!(search_pattern("%"), r"%\%%");
        assert_eq!(search_pattern("_off"), r"%\_off%");
        assert_eq!(search_pattern("back\\slash"), r"%back\\slash%");
        assert_eq!(search_pattern("100% _ %"), r"%100\% \_ \%%");
        assert_eq!(search_pattern(""), "%%");
    }

    #[test]
    fn poisoned_connection_lock_reports_the_internal_error() {
        use std::panic;
        let dir = tempfile::tempdir().expect("tempdir for the poisoned lock");
        let store = HistoryStore::open(&dir.path().join("history.db")).expect("store opens");
        let panicked = panic::catch_unwind(panic::AssertUnwindSafe(|| {
            let _guard = store.conn.lock().expect("fresh lock");
            panic!("poison the history connection lock");
        }));
        assert!(panicked.is_err());
        let error = store
            .clear()
            .expect_err("poisoned lock refuses the statement");
        assert_eq!(error.category_id(), "internal_app_error");
    }
}
