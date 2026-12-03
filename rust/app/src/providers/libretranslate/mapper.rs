use serde::Deserialize;
use serde_json::Value;

use crate::document_layer::normalize_document_formats;
use crate::error::{
    CoreError, ErrorCategory, map_http_status_to_category, truncate_provider_detail,
};
use crate::http::{MESSAGE_SEPARATOR, ProviderErrorMapper, app_message_error};
use crate::providers::normalize_language::{NormalizeLanguageInput, normalize_language};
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

#[derive(Deserialize)]
struct LibreLanguageEntry {
    code: String,
    name: String,
    targets: Option<Value>,
}

fn map_language_entry(entry: &Value) -> Result<Language, CoreError> {
    let parsed = match entry {
        Value::Object(_) => serde_json::from_value::<LibreLanguageEntry>(entry.clone()).ok(),
        _ => None,
    };
    let Some(parsed) = parsed else {
        return Err(invalid_response("/languages entry missing code or name"));
    };
    normalize_language(NormalizeLanguageInput {
        provider: PROVIDER_ID,
        provider_code: parsed.code,
        name: parsed.name,
        code: None,
        supports_source: true,
        supports_target: targets_allow_target(parsed.targets.as_ref()),
    })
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
        confidence: first.get("confidence").and_then(Value::as_f64),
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
    Ok(normalize_document_formats(
        formats.iter().filter_map(Value::as_str).map(str::trim),
    ))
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
    let truncated = truncate_provider_detail(&detail);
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
