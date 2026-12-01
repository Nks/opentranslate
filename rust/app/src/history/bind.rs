use rusqlite::types::Value as SqliteValue;
use serde_json::Value;

use crate::error::{CoreError, ErrorParts};

const BIND_TYPE_MESSAGE: &str =
    "SQLite3 can only bind numbers, strings, bigints, buffers, and null";

pub(crate) fn bind_value(value: Option<&Value>) -> Result<SqliteValue, CoreError> {
    match value {
        Some(Value::Null) => Ok(SqliteValue::Null),
        None | Some(Value::Bool(_) | Value::Array(_) | Value::Object(_)) => Err(bind_type_error()),
        Some(Value::String(text)) => Ok(SqliteValue::Text(text.clone())),
        Some(Value::Number(number)) => {
            Ok(number.as_f64().map_or(SqliteValue::Null, SqliteValue::Real))
        }
    }
}

pub(crate) fn coalesce_nullish(value: Option<&Value>, fallback: f64) -> Value {
    match value {
        None | Some(Value::Null) => Value::from(fallback),
        Some(inner) => inner.clone(),
    }
}

pub(crate) fn bind_type_error() -> CoreError {
    CoreError::Unknown(ErrorParts::with_detail(
        "TypeError",
        BIND_TYPE_MESSAGE,
        "",
        BIND_TYPE_MESSAGE,
    ))
}

pub(crate) fn sqlite_error(message: &str) -> CoreError {
    CoreError::Unknown(ErrorParts::with_detail("SqliteError", message, "", message))
}

#[cfg(test)]
mod tests {
    use super::{bind_value, coalesce_nullish, sqlite_error};
    use rusqlite::types::Value as SqliteValue;
    use serde_json::{Value, json};

    fn bind(text: &str) -> Result<SqliteValue, crate::error::CoreError> {
        let value: Value = serde_json::from_str(text).unwrap();
        bind_value(Some(&value))
    }

    #[test]
    fn absent_throws_type_error_like_better_sqlite3_undefined() {
        let error = bind_value(None).err().unwrap();
        assert_eq!(error.category_id(), "unknown");
        assert_eq!(error.error_name(), "TypeError");
        assert_eq!(
            error.parts().message,
            "SQLite3 can only bind numbers, strings, bigints, buffers, and null"
        );
        assert_eq!(bind(r"null"), Ok(SqliteValue::Null));
    }

    #[test]
    fn numbers_bind_as_real_like_better_sqlite3_doubles() {
        assert_eq!(bind("42"), Ok(SqliteValue::Real(42.0)));
        assert_eq!(bind("2.5"), Ok(SqliteValue::Real(2.5)));
        assert_eq!(bind("1e+21"), Ok(SqliteValue::Real(1e21)));
        assert_eq!(bind("-0.0"), Ok(SqliteValue::Real(-0.0)));
    }

    #[test]
    fn strings_bind_as_text() {
        assert_eq!(bind(r#""42""#), Ok(SqliteValue::Text("42".to_owned())));
    }

    #[test]
    fn boolean_array_object_throw_the_driver_type_error() {
        for loose in ["true", "false", "[1]", r#"{"a":1}"#] {
            let error = bind(loose).err().unwrap();
            assert_eq!(error.category_id(), "unknown");
            assert_eq!(error.error_name(), "TypeError");
            assert_eq!(
                error.parts().message,
                "SQLite3 can only bind numbers, strings, bigints, buffers, and null"
            );
            assert_eq!(error.parts().app_text, "");
            assert!(error.parts().detail.is_some());
        }
    }

    #[test]
    fn coalesce_replaces_absent_and_null_only() {
        assert_eq!(coalesce_nullish(None, 50.0), json!(50.0));
        assert_eq!(coalesce_nullish(Some(&Value::Null), 50.0), json!(50.0));
        assert_eq!(coalesce_nullish(Some(&json!(0)), 50.0), json!(0));
        assert_eq!(coalesce_nullish(Some(&json!(-1)), 50.0), json!(-1));
        assert_eq!(coalesce_nullish(Some(&json!("10")), 50.0), json!("10"));
        assert_eq!(coalesce_nullish(Some(&json!(false)), 0.0), json!(false));
    }

    #[test]
    fn sqlite_errors_carry_the_library_text_as_detail() {
        let error = sqlite_error("NOT NULL constraint failed: history.source_text");
        assert_eq!(error.category_id(), "unknown");
        assert_eq!(error.error_name(), "SqliteError");
        assert_eq!(error.parts().app_text, "");
        assert_eq!(
            error.parts().detail.as_deref(),
            Some("NOT NULL constraint failed: history.source_text")
        );
    }
}
