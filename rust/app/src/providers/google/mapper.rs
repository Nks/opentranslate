use serde::Deserialize;
use serde_json::Value;

use crate::error::{
    CoreError, ErrorCategory, map_http_status_to_category, truncate_provider_detail,
};
use crate::http::{ProviderErrorMapper, app_message_error};
use crate::providers::normalize_language::{NormalizeLanguageInput, normalize_language};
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

#[derive(Deserialize)]
struct GoogleLanguageEntry {
    language: String,
    name: Option<String>,
}

fn map_language_entry(entry: &Value) -> Result<Language, CoreError> {
    let parsed = match entry {
        Value::Object(_) => serde_json::from_value::<GoogleLanguageEntry>(entry.clone()).ok(),
        _ => None,
    };
    let Some(parsed) = parsed else {
        return Err(invalid_response("/v2/languages entry missing language"));
    };
    let provider_code = parsed.language;
    normalize_language(NormalizeLanguageInput {
        provider: PROVIDER_ID,
        name: parsed.name.unwrap_or_else(|| provider_code.clone()),
        code: None,
        supports_source: true,
        supports_target: true,
        provider_code,
    })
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
        confidence: first.get("confidence").and_then(Value::as_f64),
    })
}

#[must_use]
pub(crate) fn google_http_error(status: u16, body: Option<&Value>) -> CoreError {
    let category = google_specific_category(status, body)
        .unwrap_or_else(|| map_http_status_to_category(status));
    let detail = extract_google_error_message(body).unwrap_or_else(|| format!("http {status}"));
    let truncated = truncate_provider_detail(&detail);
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
    text.match_indices("not").any(|(offset, needle)| {
        let after = &text[offset + needle.len()..];
        let rest = after.trim_start_matches(char::is_whitespace);
        rest.len() < after.len() && rest.starts_with("supported")
    })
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

fn invalid_response(reason: &str) -> CoreError {
    app_message_error(
        ErrorCategory::InvalidProviderResponse,
        &format!("google: {reason}"),
    )
}
