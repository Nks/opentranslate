use serde_json::Value;

use crate::error::{
    CoreError, ErrorCategory, ErrorParts, map_http_status_to_category, truncate_provider_detail,
};
use crate::http::{MESSAGE_SEPARATOR, ProviderErrorMapper, app_message_error};
use crate::ported::docformats::normalize_document_formats;
use crate::providers::normalize_language::{
    NormalizeLanguageInput, normalize_language, require_non_empty_provider_code,
};
use crate::types::js_number::JsNumber;
use crate::types::languages::Language;
use crate::types::translation::{
    LanguageDetectionResult, SourceLanguageSelection, TranslationOutput,
};

use super::PROVIDER_ID;

const DOCUMENT_REJECTION_STATUSES: [u16; 2] = [400, 403];
const DOCUMENT_REJECTION_NEEDLES: [&str; 2] = [
    "file format not supported",
    "files translation are disabled",
];

pub(crate) struct LibreTranslateErrorMapper;

impl ProviderErrorMapper for LibreTranslateErrorMapper {
    fn map_error(&self, status: u16, body: Option<Value>) -> CoreError {
        libre_http_error(status, body.as_ref())
    }
}

#[must_use]
pub(crate) fn to_libre_source_code(source: &SourceLanguageSelection) -> &str {
    match source {
        SourceLanguageSelection::Auto => "auto",
        SourceLanguageSelection::Explicit { code } => code,
    }
}

pub(crate) fn map_libre_languages(native: &Value) -> Result<Vec<Language>, CoreError> {
    let Some(entries) = native.as_array() else {
        return Err(invalid_response("/languages response must be an array"));
    };
    entries.iter().map(map_language_entry).collect()
}

fn map_language_entry(entry: &Value) -> Result<Language, CoreError> {
    let provider_code =
        require_non_empty_provider_code(entry_text(entry, "code", "input.providerCode")?)?;
    normalize_language(NormalizeLanguageInput {
        provider_code,
        name: entry_text(entry, "name", "input.name")?.to_owned(),
        code: None,
        supports_source: true,
        supports_target: entry_targets_target(entry),
    })
}

fn entry_text<'entry>(
    entry: &'entry Value,
    field: &str,
    expression: &str,
) -> Result<&'entry str, CoreError> {
    match entry {
        Value::Object(fields) => match fields.get(field) {
            Some(Value::String(text)) => Ok(text),
            Some(Value::Null) => Err(cannot_read("null", "trim")),
            Some(_) => Err(not_a_function(expression)),
            None => Err(cannot_read("undefined", "trim")),
        },
        Value::Null => Err(cannot_read("null", field)),
        _ => Err(cannot_read("undefined", "trim")),
    }
}

fn entry_targets_target(entry: &Value) -> bool {
    match entry {
        Value::Object(fields) => targets_allow_target(fields.get("targets")),
        _ => true,
    }
}

fn targets_allow_target(targets: Option<&Value>) -> bool {
    match targets {
        None | Some(Value::Null | Value::Bool(false) | Value::String(_)) => true,
        Some(Value::Array(items)) => !items.is_empty(),
        Some(Value::Number(number)) => number.as_f64() == Some(0.0),
        Some(_) => false,
    }
}

pub(crate) fn map_libre_detection(native: &Value) -> Result<LanguageDetectionResult, CoreError> {
    let Some(entries) = native.as_array().filter(|items| !items.is_empty()) else {
        return Err(invalid_response(
            "/detect response must be a non-empty array",
        ));
    };
    let first = &entries[0];
    let Some(language) = field_text(first, "language").filter(|text| !text.is_empty()) else {
        return Err(invalid_response("/detect response missing language field"));
    };
    Ok(LanguageDetectionResult {
        detected_language: language.to_owned(),
        confidence: first
            .get("confidence")
            .and_then(Value::as_f64)
            .map(JsNumber::new),
    })
}

pub(crate) fn map_libre_translation(native: &Value) -> Result<TranslationOutput, CoreError> {
    let Some(translated_text) =
        field_text(native, "translatedText").filter(|text| !text.is_empty())
    else {
        return Err(invalid_response(
            "/translate response missing translatedText",
        ));
    };
    let detected = field_text(
        native.get("detectedLanguage").unwrap_or(&Value::Null),
        "language",
    )
    .filter(|text| !text.is_empty())
    .map(str::to_owned);
    Ok(TranslationOutput {
        translated_text: translated_text.to_owned(),
        detected_source_language: detected,
        provider: PROVIDER_ID.to_owned(),
        raw_metadata: None,
    })
}

pub(crate) fn map_libre_file_formats(native: &Value) -> Result<Vec<String>, CoreError> {
    if !matches!(native, Value::Object(_) | Value::Array(_)) {
        return Err(invalid_response(
            "/frontend/settings response must be an object",
        ));
    }
    if field_value(native, "filesTranslation")
        .is_some_and(|value| matches!(value, Value::Bool(false)))
    {
        return Ok(Vec::new());
    }
    let Some(formats) = native.get("supportedFilesFormat").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    Ok(normalize_document_formats(&Value::Array(formats.clone())).unwrap_or_default())
}

pub(crate) fn map_libre_file_translation(native: &Value) -> Result<String, CoreError> {
    field_text(native, "translatedFileUrl")
        .filter(|url| !url.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| invalid_response("/translate_file response missing translatedFileUrl"))
}

#[must_use]
pub(crate) fn libre_http_error(status: u16, body: Option<&Value>) -> CoreError {
    let detail = error_detail(body);
    let category = if is_document_rejection(status, &detail) {
        ErrorCategory::UnsupportedDocumentType
    } else {
        map_http_status_to_category(status)
    };
    let truncated = truncate_provider_detail(&detail).unwrap_or_default();
    app_message_error(
        category,
        &format!("libretranslate: http {status} {MESSAGE_SEPARATOR} {truncated}"),
    )
}

fn error_detail(body: Option<&Value>) -> String {
    match body {
        Some(Value::String(text)) if !text.is_empty() => text.clone(),
        Some(object @ Value::Object(_)) => match object.get("error") {
            Some(Value::String(text)) if !text.is_empty() => text.clone(),
            _ => "unknown".to_owned(),
        },
        _ => "unknown".to_owned(),
    }
}

fn is_document_rejection(status: u16, detail: &str) -> bool {
    DOCUMENT_REJECTION_STATUSES.contains(&status) && {
        let lowered = detail.to_lowercase();
        DOCUMENT_REJECTION_NEEDLES
            .iter()
            .any(|needle| lowered.contains(needle))
    }
}

fn field_text<'value>(value: &'value Value, field: &str) -> Option<&'value str> {
    field_value(value, field).and_then(Value::as_str)
}

fn field_value<'value>(value: &'value Value, field: &str) -> Option<&'value Value> {
    match value {
        Value::Object(fields) => fields.get(field),
        _ => None,
    }
}

fn invalid_response(reason: &str) -> CoreError {
    app_message_error(
        ErrorCategory::InvalidProviderResponse,
        &format!("libretranslate: {reason}"),
    )
}

fn cannot_read(kind: &str, property: &str) -> CoreError {
    type_error(&format!(
        "Cannot read properties of {kind} (reading '{property}')"
    ))
}

fn not_a_function(expression: &str) -> CoreError {
    type_error(&format!("{expression}.trim is not a function"))
}

fn type_error(message: &str) -> CoreError {
    CoreError::Unknown(ErrorParts::with_detail("TypeError", message, "", message))
}
