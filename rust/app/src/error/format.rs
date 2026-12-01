use super::{ErrorCategory, Thrown};
use crate::ported::errors::{extract_provider_hint, space_run, strip_ipc_wrapper};
use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "ffi", derive(uniffi::Record))]
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FormattedError {
    pub short: String,
    pub detail: String,
    pub category: String,
}

const APP_ERROR_PREFIX: &str = "AppError:";

#[must_use]
pub fn format_error_message(err: Thrown<'_>) -> FormattedError {
    let raw = err.raw_message();
    let stripped = match strip_ipc_wrapper(&raw) {
        Ok(stripped) => stripped,
        Err(_) => raw.clone(),
    };
    let chars: Vec<char> = stripped.chars().collect();
    let (prefix_len, raw_id) = category_prefix(&chars).unwrap_or((0, String::new()));
    let category = ErrorCategory::from_id(&raw_id);
    let body_start = prefix_len + app_error_prefix_len(&chars[prefix_len..]);
    let body: String = chars[body_start..].iter().collect();
    let friendly = category.map_or_else(
        || ErrorCategory::InternalAppError.friendly_text(),
        ErrorCategory::friendly_text,
    );
    let hint = extract_provider_hint(&body)
        .ok()
        .flatten()
        .filter(|text| !text.is_empty());
    let short = hint.map_or_else(|| friendly.to_owned(), |text| format!("{friendly} {text}"));
    FormattedError {
        short,
        detail: stripped,
        category: category.map_or("unknown", ErrorCategory::as_id).to_owned(),
    }
}

fn category_prefix(chars: &[char]) -> Option<(usize, String)> {
    if chars.first() != Some(&'[') {
        return None;
    }
    let mut pos = 1;
    while matches!(chars.get(pos), Some(symbol) if *symbol == '_' || symbol.is_ascii_lowercase()) {
        pos += 1;
    }
    if pos == 1 || chars.get(pos) != Some(&']') {
        return None;
    }
    let id: String = chars[1..pos].iter().collect();
    pos += 1;
    pos += space_run(chars, pos);
    Some((pos, id))
}

fn app_error_prefix_len(chars: &[char]) -> usize {
    let prefix_len = APP_ERROR_PREFIX.chars().count();
    if APP_ERROR_PREFIX
        .chars()
        .enumerate()
        .any(|(index, symbol)| chars.get(index) != Some(&symbol))
    {
        return 0;
    }
    prefix_len + space_run(chars, prefix_len)
}

#[cfg(test)]
mod tests {
    use super::FormattedError;
    use super::format_error_message;
    use crate::error::{CoreError, ErrorCategory, ErrorParts, Thrown};
    use std::io::Error as IoError;

    fn thrown(message: &str) -> FormattedError {
        format_error_message(Thrown::Std(&IoError::other(message)))
    }

    #[test]
    fn strips_the_electron_ipc_wrapper_from_the_detail_error_format_15() {
        let formatted = thrown(
            "Error invoking remote method 'translation:translate': Error: \
             [invalid_provider_response] AppError: libretranslate: http 400",
        );
        assert_eq!(
            formatted.detail,
            "[invalid_provider_response] AppError: libretranslate: http 400"
        );
        assert!(!formatted.detail.contains("Error invoking remote method"));
    }

    #[test]
    fn detects_the_category_from_a_prefix_error_format_27() {
        let formatted = thrown(
            "Error invoking remote method \"translation:translate\": Error: \
             [authentication_failure] AppError: provider rejected key",
        );
        assert_eq!(formatted.category, "authentication_failure");
        assert!(formatted.short.to_lowercase().contains("credentials"));
    }

    #[test]
    fn appends_the_provider_hint_to_the_friendly_sentence_error_format_37() {
        let formatted = thrown(
            "Error invoking remote method 'translation:translate': Error: \
             [invalid_provider_response] AppError: libretranslate: http 400 \u{2014} Visit \
             https://portal.libretranslate.com to get an API key",
        );
        assert!(
            formatted
                .short
                .contains("Visit https://portal.libretranslate.com")
        );
        assert!(
            formatted
                .short
                .to_lowercase()
                .contains("unexpected response")
        );
    }

    #[test]
    fn strips_the_preload_channel_prefix_in_front_of_the_ipc_wrapper_error_format_47() {
        let formatted = thrown(
            "[document:translate] Error invoking remote method 'document:translate': Error: \
             [unsupported_document_type] AppError: document: unsupported file type \".pdf\" \
             \u{2014} Supported formats: .txt, .docx",
        );
        assert_eq!(formatted.category, "unsupported_document_type");
        assert_eq!(
            formatted.detail,
            "[unsupported_document_type] AppError: document: unsupported file type \".pdf\" \
             \u{2014} Supported formats: .txt, .docx"
        );
        assert!(formatted.short.contains("Supported formats: .txt, .docx"));
    }

    #[test]
    fn falls_back_to_internal_friendly_copy_when_category_is_unknown_error_format_60() {
        let formatted = thrown("boom");
        assert_eq!(formatted.category, "unknown");
        assert!(
            formatted
                .short
                .to_lowercase()
                .contains("something went wrong")
        );
        assert_eq!(formatted.detail, "boom");
    }

    #[test]
    fn handles_plain_strings_by_using_them_verbatim_error_format_69() {
        let formatted = format_error_message(Thrown::Text("plain string error"));
        assert_eq!(formatted.detail, "plain string error");
        assert!(
            formatted
                .short
                .to_lowercase()
                .contains("something went wrong")
        );
    }

    #[test]
    fn maps_every_defined_category_to_its_friendly_sentence_error_format_76() {
        for category in ErrorCategory::ALL {
            let message = format!("[{}] AppError: synthetic", category.as_id());
            let formatted = thrown(&message);
            assert_eq!(formatted.category, category.as_id());
            assert_eq!(formatted.short, category.friendly_text());
            assert!(formatted.short.chars().count() > 10);
        }
    }

    #[test]
    fn formats_a_core_error_from_its_rendered_line_contract_307() {
        let error = CoreError::RateLimited(ErrorParts::app(
            "AppError",
            "libretranslate: http 429 \u{2014} Too Many Requests",
        ));
        let formatted = format_error_message(Thrown::Core(&error));
        assert_eq!(formatted.category, "rate_limited");
        assert_eq!(
            formatted.detail,
            "[rate_limited] AppError: libretranslate: http 429 \u{2014} Too Many Requests"
        );
        assert_eq!(
            formatted.short,
            "Provider rate-limited the request. Wait a moment and retry. Too Many Requests"
        );
    }

    #[test]
    fn keeps_no_trailing_space_when_the_hint_is_empty() {
        let formatted = thrown("boom \u{2014}   ");
        assert_eq!(
            formatted.short,
            "Something went wrong. See details for the underlying error."
        );
        assert_eq!(formatted.detail, "boom \u{2014}   ");
    }
}
