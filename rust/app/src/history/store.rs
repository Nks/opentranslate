use std::path::Path;

use rusqlite::{Connection, params_from_iter, types::Value as SqliteValue};
use serde_json::{Value, json};

use crate::error::CoreError;
use crate::history::bind::{bind_value, coalesce_nullish, sqlite_error};
use crate::types::history::{HistoryEntry, HistoryListRequest, HistorySearchRequest};
use crate::types::js_template_string;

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

const INSERT_SQL: &str = r"
    INSERT INTO history (id, source_text, translated_text, source_lang, target_lang, provider, created_at)
    VALUES (@id, @sourceText, @translatedText, @sourceLang, @targetLang, @provider, @createdAt)
  ";

const LIST_SQL: &str = "SELECT * FROM history ORDER BY created_at DESC LIMIT @limit OFFSET @offset";

const SEARCH_SQL: &str = "SELECT * FROM history WHERE source_text LIKE @pattern OR translated_text LIKE @pattern ORDER BY created_at DESC LIMIT @limit";

const DELETE_SQL: &str = "DELETE FROM history WHERE id = @id";

const CLEAR_SQL: &str = "DELETE FROM history";

const PRUNE_OLD_SQL: &str = "DELETE FROM history WHERE created_at < @cutoff";

const PRUNE_EXCESS_SQL: &str = "DELETE FROM history WHERE id NOT IN (SELECT id FROM history ORDER BY created_at DESC LIMIT @keep)";

pub(crate) struct HistoryStore {
    conn: Connection,
}

impl HistoryStore {
    pub(crate) fn open(path: &Path) -> Result<Self, rusqlite::Error> {
        let conn = Connection::open(path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.execute_batch(SCHEMA_SQL)?;
        Ok(Self { conn })
    }

    pub(crate) fn insert(&self, entry: &HistoryEntry) -> Result<(), CoreError> {
        let values = [
            SqliteValue::Text(entry.id.clone()),
            bind_value(Some(&entry.source_text))?,
            bind_value(Some(&entry.translated_text))?,
            bind_value(Some(&entry.source_language_code))?,
            bind_value(Some(&entry.target_language_code))?,
            bind_value(Some(&entry.provider))?,
            SqliteValue::Text(entry.created_at.clone()),
        ];
        self.run(INSERT_SQL, &values)
    }

    pub(crate) fn list(&self, input: &HistoryListRequest) -> Result<Vec<HistoryEntry>, CoreError> {
        let limit = bind_value(Some(&coalesce_nullish(input.limit.as_ref(), 50.0)))?;
        let offset = bind_value(Some(&coalesce_nullish(input.offset.as_ref(), 0.0)))?;
        self.query(LIST_SQL, &[limit, offset])
    }

    pub(crate) fn search(
        &self,
        input: &HistorySearchRequest,
    ) -> Result<Vec<HistoryEntry>, CoreError> {
        let pattern = search_pattern(input.query.as_ref());
        let limit = bind_value(Some(&coalesce_nullish(input.limit.as_ref(), 50.0)))?;
        self.query(SEARCH_SQL, &[SqliteValue::Text(pattern), limit])
    }

    pub(crate) fn delete_entry(&self, id: Option<&Value>) -> Result<(), CoreError> {
        self.run(DELETE_SQL, &[bind_value(id)?])
    }

    pub(crate) fn clear(&self) -> Result<(), CoreError> {
        self.run(CLEAR_SQL, &[])
    }

    pub(crate) fn prune_older_than(&self, cutoff: &str) -> Result<(), CoreError> {
        self.run(PRUNE_OLD_SQL, &[SqliteValue::Text(cutoff.to_owned())])
    }

    pub(crate) fn prune_to_first_hundred(&self) -> Result<(), CoreError> {
        self.run(PRUNE_EXCESS_SQL, &[SqliteValue::Real(100.0)])
    }

    fn run(&self, sql: &str, values: &[SqliteValue]) -> Result<(), CoreError> {
        self.conn
            .execute(sql, params_from_iter(values.iter()))
            .map_err(|error| sqlite_error(&error.to_string()))?;
        Ok(())
    }

    fn query(&self, sql: &str, values: &[SqliteValue]) -> Result<Vec<HistoryEntry>, CoreError> {
        let rows = self
            .conn
            .prepare(sql)
            .map_err(|error| sqlite_error(&error.to_string()))?
            .query_map(params_from_iter(values.iter()), map_row)
            .map_err(|error| sqlite_error(&error.to_string()))?
            .collect::<Result<Vec<HistoryEntry>, rusqlite::Error>>()
            .map_err(|error| sqlite_error(&error.to_string()))?;
        Ok(rows)
    }
}

pub(crate) fn search_pattern(query: Option<&Value>) -> String {
    format!("%{}%", js_template_string(query))
}

fn map_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<HistoryEntry> {
    Ok(HistoryEntry {
        id: row.get("id")?,
        source_text: column_json(row, "source_text")?,
        translated_text: column_json(row, "translated_text")?,
        source_language_code: column_json(row, "source_lang")?,
        target_language_code: column_json(row, "target_lang")?,
        provider: column_json(row, "provider")?,
        created_at: row.get("created_at")?,
    })
}

fn column_json(row: &rusqlite::Row<'_>, column: &str) -> rusqlite::Result<Value> {
    let value: SqliteValue = row.get(column)?;
    Ok(sqlite_json(&value))
}

fn sqlite_json(value: &SqliteValue) -> Value {
    match value {
        SqliteValue::Null => Value::Null,
        SqliteValue::Integer(number) => json!(*number),
        SqliteValue::Real(double) => json!(*double),
        SqliteValue::Text(text) => json!(text),
        SqliteValue::Blob(bytes) => json!(String::from_utf8_lossy(bytes)),
    }
}

#[cfg(test)]
mod tests {
    use super::{search_pattern, sqlite_json};
    use crate::types::history::HistorySearchRequest;
    use rusqlite::types::Value as SqliteValue;
    use serde_json::{Value, json};

    fn query_of(text: &str) -> Option<Value> {
        let request: HistorySearchRequest = serde_json::from_str(text).unwrap();
        request.query
    }

    #[test]
    fn search_pattern_wraps_the_js_string_of_the_loose_query() {
        assert_eq!(
            search_pattern(query_of(r#"{"query":"world"}"#).as_ref()),
            "%world%"
        );
        assert_eq!(search_pattern(query_of(r#"{"query":42}"#).as_ref()), "%42%");
        assert_eq!(
            search_pattern(query_of(r#"{"query":null}"#).as_ref()),
            "%null%"
        );
        assert_eq!(
            search_pattern(query_of(r#"{"limit":2}"#).as_ref()),
            "%undefined%"
        );
        assert_eq!(
            search_pattern(query_of(r#"{"query":{"a":1}}"#).as_ref()),
            "%[object Object]%"
        );
    }

    #[test]
    fn sqlite_values_map_to_json_like_the_reader() {
        assert_eq!(sqlite_json(&SqliteValue::Null), Value::Null);
        assert_eq!(sqlite_json(&SqliteValue::Integer(42)), json!(42));
        assert_eq!(sqlite_json(&SqliteValue::Real(2.5)), json!(2.5));
        assert_eq!(sqlite_json(&SqliteValue::Text("hi".into())), json!("hi"));
        assert_eq!(sqlite_json(&SqliteValue::Blob(b"hi".to_vec())), json!("hi"));
    }
}
