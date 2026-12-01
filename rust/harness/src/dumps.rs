use std::io::ErrorKind;
use std::path::Path;

use opentranslate_core::error::CoreError;
use rusqlite::types::ValueRef;
use rusqlite::{Connection, OpenFlags};
use serde_json::{Map, Value};

use crate::lines::library_failure;

pub(crate) const SETTINGS_FILE_NAME: &str = "settings.json";
pub(crate) const SECRETS_FILE_NAME: &str = "secrets.json";
const HISTORY_DB_FILE: &str = "history.db";

const HISTORY_DUMP_SQL: &str = "SELECT id AS id, source_text AS sourceText, \
    translated_text AS translatedText, source_lang AS sourceLanguageCode, \
    target_lang AS targetLanguageCode, provider AS provider, created_at AS createdAt \
    FROM history ORDER BY created_at DESC, rowid DESC";

pub(crate) fn dump_json_file(root: &Path, name: &str) -> Result<Value, CoreError> {
    let target = root.join(name);
    let raw = match std::fs::read(&target) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Value::Null),
        Err(error) => return Err(library_failure("Error", &error.to_string())),
    };
    let text = String::from_utf8_lossy(&raw).into_owned();
    serde_json::from_str::<Value>(&text)
        .map_err(|error| library_failure("SyntaxError", &error.to_string()))
}

pub(crate) fn dump_history(root: &Path) -> Result<Value, CoreError> {
    let connection =
        Connection::open_with_flags(root.join(HISTORY_DB_FILE), OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(|error| sqlite_failure(&error))?;
    let mut statement = connection
        .prepare(HISTORY_DUMP_SQL)
        .map_err(|error| sqlite_failure(&error))?;
    let names: Vec<String> = statement.column_names().map(str::to_owned).collect();
    let rows = statement
        .query_map([], |row| row_to_json(row, &names))
        .map_err(|error| sqlite_failure(&error))?
        .collect::<Result<Vec<Value>, rusqlite::Error>>()
        .map_err(|error| sqlite_failure(&error))?;
    Ok(Value::Array(rows))
}

fn row_to_json(row: &rusqlite::Row<'_>, names: &[String]) -> rusqlite::Result<Value> {
    let mut entry = Map::new();
    for (index, name) in names.iter().enumerate() {
        entry.insert(name.clone(), column_value(row, index)?);
    }
    Ok(Value::Object(entry))
}

fn column_value(row: &rusqlite::Row<'_>, index: usize) -> rusqlite::Result<Value> {
    let value = match row.get_ref(index)? {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(number) => Value::from(number),
        ValueRef::Real(double) => Value::from(double),
        ValueRef::Text(text) => Value::String(String::from_utf8_lossy(text).into_owned()),
        ValueRef::Blob(bytes) => buffer_value(bytes),
    };
    Ok(value)
}

fn buffer_value(bytes: &[u8]) -> Value {
    let mut buffer = Map::new();
    buffer.insert("type".to_owned(), Value::String("Buffer".to_owned()));
    buffer.insert(
        "data".to_owned(),
        Value::Array(bytes.iter().copied().map(Value::from).collect()),
    );
    Value::Object(buffer)
}

fn sqlite_failure(error: &rusqlite::Error) -> CoreError {
    library_failure("SqliteError", &error.to_string())
}
