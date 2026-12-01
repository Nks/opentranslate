use serde_json::Value;

use crate::error::{
    CoreError, ErrorCategory, ErrorParts, map_http_status_to_category, truncate_provider_detail,
};
use crate::http::{ProviderErrorMapper, app_message_error};
use crate::ported::js::is_js_whitespace;
use crate::providers::normalize_language::{NormalizeLanguageInput, normalize_language};
use crate::types::js_number::JsNumber;
use crate::types::languages::Language;
use crate::types::translation::{LanguageDetectionResult, TranslationOutput};

use super::PROVIDER_ID;

pub(crate) struct GoogleErrorMapper;

impl ProviderErrorMapper for GoogleErrorMapper {
    fn map_error(&self, status: u16, body: Option<Value>) -> CoreError {
        google_http_error(status, body.as_ref())
    }
}

pub(crate) fn map_google_languages(native: &Value) -> Result<Vec<Language>, CoreError> {
    let Some(entries) = native
        .get("data")
        .and_then(|data| data.get("languages"))
        .and_then(Value::as_array)
    else {
        return Err(invalid_response(
            "/v2/languages response missing data.languages",
        ));
    };
    entries.iter().map(map_language_entry).collect()
}

fn map_language_entry(entry: &Value) -> Result<Language, CoreError> {
    let provider_code = entry_text(entry, "language", "input.providerCode")?;
    normalize_language(NormalizeLanguageInput {
        provider_code: provider_code.to_owned(),
        name: entry_name(entry, provider_code)?,
        code: None,
        supports_source: true,
        supports_target: true,
    })
}

fn entry_name(entry: &Value, provider_code: &str) -> Result<String, CoreError> {
    match entry.get("name") {
        None | Some(Value::Null) => Ok(provider_code.to_owned()),
        Some(Value::String(name)) => Ok(name.clone()),
        Some(_) => Err(not_a_function("input.name")),
    }
}

pub(crate) fn map_google_translation(native: &Value) -> Result<TranslationOutput, CoreError> {
    let Some(entries) = native
        .get("data")
        .and_then(|data| data.get("translations"))
        .and_then(Value::as_array)
        .filter(|items| !items.is_empty())
    else {
        return Err(invalid_response("/v2 response missing data.translations"));
    };
    let first = &entries[0];
    let Some(translated_text) = first.get("translatedText").and_then(Value::as_str) else {
        return Err(invalid_response(
            "/v2 translation entry missing translatedText",
        ));
    };
    Ok(TranslationOutput {
        translated_text: translated_text.to_owned(),
        detected_source_language: field_text(first, "detectedSourceLanguage")
            .filter(|text| !text.is_empty())
            .map(str::to_owned),
        provider: PROVIDER_ID.to_owned(),
        raw_metadata: None,
    })
}

pub(crate) fn map_google_detection(native: &Value) -> Result<LanguageDetectionResult, CoreError> {
    let Some(matrix) = native
        .get("data")
        .and_then(|data| data.get("detections"))
        .and_then(Value::as_array)
        .filter(|rows| !rows.is_empty())
    else {
        return Err(invalid_response("/v2/detect response missing detections"));
    };
    let Some(row) = matrix[0].as_array().filter(|items| !items.is_empty()) else {
        return Err(invalid_response("/v2/detect row empty"));
    };
    let first = &row[0];
    let Some(language) = field_text(first, "language") else {
        return Err(invalid_response("/v2/detect row missing language"));
    };
    Ok(LanguageDetectionResult {
        detected_language: language.to_owned(),
        confidence: first
            .get("confidence")
            .and_then(Value::as_f64)
            .map(JsNumber::new),
    })
}

#[must_use]
pub(crate) fn google_http_error(status: u16, body: Option<&Value>) -> CoreError {
    let category = google_specific_category(status, body)
        .unwrap_or_else(|| map_http_status_to_category(status));
    let detail = extract_google_error_message(body).unwrap_or_else(|| format!("http {status}"));
    let truncated = truncate_provider_detail(&detail).unwrap_or_default();
    app_message_error(category, &format!("google: {truncated}"))
}

fn google_specific_category(status: u16, body: Option<&Value>) -> Option<ErrorCategory> {
    if status != 400 {
        return None;
    }
    let error = body?.as_object()?.get("error")?;
    let error_status = string_field(error, "status");
    if error_status == Some("INVALID_ARGUMENT")
        && mentions_unsupported_language(string_field(error, "message").unwrap_or(""))
    {
        return Some(ErrorCategory::UnsupportedLanguage);
    }
    if matches!(error_status, Some("PERMISSION_DENIED" | "UNAUTHENTICATED")) {
        return Some(ErrorCategory::AuthenticationFailure);
    }
    if error_status == Some("RESOURCE_EXHAUSTED") {
        return Some(ErrorCategory::QuotaExceeded);
    }
    None
}

fn mentions_unsupported_language(message: &str) -> bool {
    let lowered = message.to_lowercase();
    lowered.contains("language") || lowered.contains("locale") || contains_not_supported(&lowered)
}

fn contains_not_supported(text: &str) -> bool {
    let mut from = 0;
    while let Some(offset) = text[from..].find("not") {
        let after_not = &text[from + offset + "not".len()..];
        let gap = after_not.len() - after_not.trim_start_matches(is_js_whitespace).len();
        if gap > 0 && after_not[gap..].starts_with("supported") {
            return true;
        }
        from += offset + "not".len();
    }
    false
}

fn extract_google_error_message(body: Option<&Value>) -> Option<String> {
    let message = string_field(body?.as_object()?.get("error")?, "message")?;
    (!message.is_empty()).then(|| message.to_owned())
}

fn string_field<'value>(value: &'value Value, field: &str) -> Option<&'value str> {
    value.get(field).and_then(Value::as_str)
}

fn field_text<'value>(value: &'value Value, field: &str) -> Option<&'value str> {
    match value {
        Value::Object(fields) => fields.get(field).and_then(Value::as_str),
        _ => None,
    }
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

fn invalid_response(reason: &str) -> CoreError {
    app_message_error(
        ErrorCategory::InvalidProviderResponse,
        &format!("google: {reason}"),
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
