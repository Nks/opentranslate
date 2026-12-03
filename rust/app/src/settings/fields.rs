use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use crate::error::CoreError;
use crate::types::settings::ClearableText;

const OPTIONAL_TEXT_TAIL: &str = "must be a non-empty string or null";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FieldError {
    pub field: String,
    pub tail: &'static str,
}

impl FieldError {
    pub(crate) fn new(field: String, tail: &'static str) -> Self {
        Self { field, tail }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OptionalField(pub Option<String>);

pub(crate) fn update_error(label: &str, tail: &str) -> CoreError {
    CoreError::InternalAppError {
        message: format!("Invalid settings update at {label}: {tail}"),
    }
}

pub(crate) fn app_field_error(field: &str, tail: &str) -> CoreError {
    update_error(&format!("app.{field}"), tail)
}

pub(crate) fn provider_slice_error(provider_id: &str, tail: &str) -> CoreError {
    CoreError::InternalAppError {
        message: format!("Invalid settings patch for provider \"{provider_id}\": {tail}"),
    }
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

pub(crate) fn set_clearable(
    target: &mut Option<String>,
    value: &ClearableText,
    field: String,
) -> Result<(), FieldError> {
    match value {
        ClearableText::Keep => Ok(()),
        ClearableText::Clear => {
            target.take();
            Ok(())
        }
        ClearableText::Set { text } if text.is_empty() => {
            Err(FieldError::new(field, OPTIONAL_TEXT_TAIL))
        }
        ClearableText::Set { text } => {
            *target = Some(text.clone());
            Ok(())
        }
    }
}

pub(crate) fn typed_value<T: DeserializeOwned>(
    map: &Map<String, Value>,
    key: &'static str,
) -> Option<T> {
    map.get(key)
        .and_then(|value| serde_json::from_value(value.clone()).ok())
}

pub(crate) fn merge_unique_capped(codes: &mut Vec<String>, item: &str, max: usize) {
    if codes.len() >= max {
        return;
    }
    if !codes.iter().any(|existing| existing == item) {
        codes.push(item.to_owned());
    }
}

#[cfg(test)]
mod tests {
    use super::{FieldError, app_field_error, bool_field, provider_slice_error, update_error};
    use crate::error::CoreError;
    use serde_json::Value;

    fn map(text: &str) -> serde_json::Map<String, Value> {
        serde_json::from_str(text).expect("object")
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
        let field_error = app_field_error("debounceMs", "must be a whole number");
        assert!(matches!(field_error, CoreError::InternalAppError { .. }));
        assert_eq!(
            field_error.message(),
            "Invalid settings update at app.debounceMs: must be a whole number"
        );
        assert_eq!(
            update_error("app", "must be true or false").message(),
            "Invalid settings update at app: must be true or false"
        );
        assert_eq!(
            update_error("providers", "must be a string").message(),
            "Invalid settings update at providers: must be a string"
        );
        assert_eq!(
            provider_slice_error("libretranslate", "Invalid URL").message(),
            "Invalid settings patch for provider \"libretranslate\": Invalid URL"
        );
    }

    #[test]
    fn nested_errors_carry_their_full_path() {
        let issue = FieldError::new(
            "shortcuts.quickTranslateEnabled".to_owned(),
            "must be true or false",
        );
        assert_eq!(
            app_field_error(&issue.field, issue.tail).message(),
            "Invalid settings update at app.shortcuts.quickTranslateEnabled: must be true or \
             false"
        );
    }
}
