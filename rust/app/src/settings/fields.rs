use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use crate::error::{CoreError, ErrorParts};
use crate::settings::defaults::MAX_DEBOUNCE_MS;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FieldError {
    pub field: String,
    pub tail: &'static str,
}

impl FieldError {
    pub(crate) fn new(field: String, tail: &'static str) -> Self {
        Self { field, tail }
    }

    pub(crate) fn under(&self, parent: &str) -> Self {
        Self {
            field: format!("{parent}.{}", self.field),
            tail: self.tail,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OptionalField(pub Option<String>);

pub(crate) fn update_error(label: &str, tail: &str) -> CoreError {
    let app_text = format!("Invalid settings update at {label}: ");
    let message = format!("{app_text}{tail}");
    CoreError::Unknown(ErrorParts::with_detail("Error", &message, &app_text, tail))
}

pub(crate) fn app_field_error(field: &str, tail: &str) -> CoreError {
    update_error(&format!("app.{field}"), tail)
}

pub(crate) fn provider_slice_error(provider_id: &str, tail: &str) -> CoreError {
    let app_text = format!("Invalid settings patch for provider \"{provider_id}\": ");
    let message = format!("{app_text}{tail}");
    CoreError::Unknown(ErrorParts::with_detail("Error", &message, &app_text, tail))
}

pub(crate) fn bool_field(
    map: &Map<String, Value>,
    key: &'static str,
) -> Result<Option<bool>, FieldError> {
    match map.get(key) {
        None => Ok(None),
        Some(Value::Bool(flag)) => Ok(Some(*flag)),
        Some(_) => Err(FieldError::new(key.to_owned(), "must be true or false")),
    }
}

pub(crate) fn any_string_field(
    map: &Map<String, Value>,
    key: &'static str,
) -> Result<Option<String>, FieldError> {
    match map.get(key) {
        None => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.clone())),
        Some(_) => Err(FieldError::new(key.to_owned(), "must be a string")),
    }
}

pub(crate) fn non_empty_string_field(
    map: &Map<String, Value>,
    key: &'static str,
) -> Result<Option<String>, FieldError> {
    match map.get(key) {
        None => Ok(None),
        Some(Value::String(text)) if !text.is_empty() => Ok(Some(text.clone())),
        Some(_) => Err(FieldError::new(
            key.to_owned(),
            "must be a non-empty string",
        )),
    }
}

pub(crate) fn optional_text(
    map: &Map<String, Value>,
    key: &'static str,
) -> Result<Option<OptionalField>, FieldError> {
    match map.get(key) {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(OptionalField(None))),
        Some(Value::String(text)) if !text.is_empty() => {
            Ok(Some(OptionalField(Some(text.clone()))))
        }
        Some(_) => Err(FieldError::new(
            key.to_owned(),
            "must be a non-empty string or null",
        )),
    }
}

pub(crate) fn optional_any_string_field(
    map: &Map<String, Value>,
    key: &'static str,
) -> Result<Option<OptionalField>, FieldError> {
    match map.get(key) {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(OptionalField(None))),
        Some(Value::String(text)) => Ok(Some(OptionalField(Some(text.clone())))),
        Some(_) => Err(FieldError::new(key.to_owned(), "must be a string or null")),
    }
}

pub(crate) fn whole_milliseconds_field(
    map: &Map<String, Value>,
    key: &'static str,
    max: Option<u64>,
    tail: &'static str,
) -> Result<Option<u32>, FieldError> {
    let Some(value) = map.get(key) else {
        return Ok(None);
    };
    let whole = value.as_u64().and_then(|number| u32::try_from(number).ok());
    match whole.filter(|number| *number > 0 || max.is_some()) {
        Some(number) if max.is_none_or(|cap| u64::from(number) <= cap) => Ok(Some(number)),
        _ => Err(FieldError::new(key.to_owned(), tail)),
    }
}

pub(crate) fn timeout_field(
    map: &Map<String, Value>,
    key: &'static str,
) -> Result<Option<u32>, FieldError> {
    whole_milliseconds_field(
        map,
        key,
        None,
        "must be a whole number of milliseconds greater than 0",
    )
}

pub(crate) fn debounce_field(
    map: &Map<String, Value>,
    key: &'static str,
) -> Result<Option<u32>, FieldError> {
    whole_milliseconds_field(
        map,
        key,
        Some(u64::from(MAX_DEBOUNCE_MS)),
        "must be a whole number of milliseconds from 0 to 5000",
    )
}

pub(crate) fn object_field<'a>(
    map: &'a Map<String, Value>,
    key: &'static str,
) -> Result<Option<&'a Map<String, Value>>, FieldError> {
    match map.get(key) {
        None => Ok(None),
        Some(Value::Object(inner)) => Ok(Some(inner)),
        Some(_) => Err(FieldError::new(key.to_owned(), "must be an object")),
    }
}

pub(crate) fn typed_value<T: DeserializeOwned>(
    map: &Map<String, Value>,
    key: &'static str,
) -> Option<T> {
    map.get(key)
        .and_then(|value| serde_json::from_value(value.clone()).ok())
}

pub(crate) fn typed_field<T: DeserializeOwned>(
    map: &Map<String, Value>,
    key: &'static str,
    tail: &'static str,
) -> Result<Option<T>, FieldError> {
    if !map.contains_key(key) {
        return Ok(None);
    }
    typed_value(map, key).ok_or_else(|| FieldError::new(key.to_owned(), tail))
}

pub(crate) fn merge_unique_capped(codes: &mut Vec<String>, item: &str, max: usize) {
    if codes.len() >= max {
        return;
    }
    if !codes.iter().any(|existing| existing == item) {
        codes.push(item.to_owned());
    }
}

pub(crate) fn unknown_keys(map: &Map<String, Value>, known: &[&str]) -> Map<String, Value> {
    let mut unknown = Map::new();
    for (key, value) in map {
        if !known.contains(&key.as_str()) {
            unknown.insert(key.clone(), value.clone());
        }
    }
    unknown
}

#[cfg(test)]
mod tests {
    use super::{
        app_field_error, bool_field, debounce_field, provider_slice_error, timeout_field,
        update_error,
    };
    use crate::error::CoreError;
    use serde_json::Value;

    fn map(text: &str) -> serde_json::Map<String, Value> {
        serde_json::from_str(text).expect("object")
    }

    #[test]
    fn whole_number_fields_accept_in_range_integers_only() {
        assert_eq!(
            debounce_field(&map(r#"{"debounceMs":600}"#), "debounceMs"),
            Ok(Some(600))
        );
        assert_eq!(debounce_field(&map("{}"), "debounceMs"), Ok(None));
        assert!(debounce_field(&map(r#"{"debounceMs":5001}"#), "debounceMs").is_err());
        assert_eq!(
            debounce_field(&map(r#"{"debounceMs":0}"#), "debounceMs"),
            Ok(Some(0))
        );
        assert!(timeout_field(&map(r#"{"requestTimeoutMs":0}"#), "requestTimeoutMs").is_err());
        assert!(timeout_field(&map(r#"{"requestTimeoutMs":-5}"#), "requestTimeoutMs").is_err());
        assert_eq!(
            timeout_field(&map(r#"{"requestTimeoutMs":15000}"#), "requestTimeoutMs"),
            Ok(Some(15_000))
        );
    }

    #[test]
    fn bool_field_reports_plain_text() {
        assert_eq!(
            bool_field(&map(r#"{"showTray":true}"#), "showTray"),
            Ok(Some(true))
        );
        let error = bool_field(&map(r#"{"showTray":"yes"}"#), "showTray").expect_err("reject");
        assert_eq!(error.field, "showTray");
        assert_eq!(error.tail, "must be true or false");
    }

    #[test]
    fn error_templates_carry_the_field_and_the_detail() {
        let CoreError::Unknown(parts) = app_field_error("debounceMs", "must be a whole number")
        else {
            panic!("unknown expected");
        };
        assert_eq!(
            parts.app_text,
            "Invalid settings update at app.debounceMs: "
        );
        assert_eq!(
            parts.message,
            "Invalid settings update at app.debounceMs: must be a whole number"
        );
        assert_eq!(parts.detail.as_deref(), Some("must be a whole number"));
        assert_eq!(parts.name, "Error");
        let CoreError::Unknown(parts) = update_error("app", "must be an object") else {
            panic!("unknown expected");
        };
        assert_eq!(parts.app_text, "Invalid settings update at app: ");
        let CoreError::Unknown(parts) = update_error("providers", "must be an object") else {
            panic!("unknown expected");
        };
        assert_eq!(parts.app_text, "Invalid settings update at providers: ");
        let CoreError::Unknown(parts) = provider_slice_error("libretranslate", "Invalid URL")
        else {
            panic!("unknown expected");
        };
        assert_eq!(
            parts.app_text,
            "Invalid settings patch for provider \"libretranslate\": "
        );
        assert_eq!(parts.detail.as_deref(), Some("Invalid URL"));
    }

    #[test]
    fn nested_errors_name_their_parent() {
        let issue = bool_field(
            &map(r#"{"quickTranslateEnabled":"yes"}"#),
            "quickTranslateEnabled",
        )
        .expect_err("reject");
        let nested = issue.under("shortcuts");
        assert_eq!(
            app_field_error(&nested.field, nested.tail).parts().app_text,
            "Invalid settings update at app.shortcuts.quickTranslateEnabled: "
        );
    }
}
