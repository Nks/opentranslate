use super::{ErrorCategory, Thrown};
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

const PROVIDER_HINT_SEPARATOR: char = '\u{2014}';

#[must_use]
pub fn format_error_message(err: Thrown<'_>) -> FormattedError {
    let raw = err.raw_message();
    let (raw_id, body) = split_category_prefix(&raw);
    let category = ErrorCategory::from_id(raw_id);
    let body = match body.strip_prefix(APP_ERROR_PREFIX) {
        Some(stripped) => stripped.trim_start(),
        None => body,
    };
    let friendly = category.map_or_else(
        || ErrorCategory::InternalAppError.friendly_text(),
        ErrorCategory::friendly_text,
    );
    let short = extract_provider_hint(body)
        .map_or_else(|| friendly.to_owned(), |hint| format!("{friendly} {hint}"));
    FormattedError {
        short,
        detail: raw,
        category: category.map_or("unknown", ErrorCategory::as_id).to_owned(),
    }
}

fn split_category_prefix(message: &str) -> (&str, &str) {
    let Some(rest) = message.strip_prefix('[') else {
        return ("", message);
    };
    let Some(end) = rest.find(']') else {
        return ("", message);
    };
    let id = &rest[..end];
    let well_formed = !id.is_empty()
        && id
            .chars()
            .all(|symbol| symbol == '_' || symbol.is_ascii_lowercase());
    if !well_formed {
        return ("", message);
    }
    (id, rest[end + 1..].trim_start())
}

fn extract_provider_hint(message: &str) -> Option<String> {
    message
        .match_indices(PROVIDER_HINT_SEPARATOR)
        .find_map(|(offset, separator)| {
            let tail = &message[offset + separator.len()..];
            let spaced = message[..offset].chars().next_back()?.is_whitespace()
                && tail.chars().next()?.is_whitespace();
            if !spaced {
                return None;
            }
            let hint = tail.trim();
            if hint.is_empty() || hint.contains('\n') || hint.contains('\r') {
                return None;
            }
            Some(hint.to_owned())
        })
}

#[cfg(test)]
mod tests {
    use super::{FormattedError, extract_provider_hint, format_error_message};
    use crate::error::{CoreError, ErrorCategory, ErrorParts, Thrown};
    use std::io::Error as IoError;

    const DASH: &str = "\u{2014}";
    const EN_DASH: &str = "\u{2013}";
    const HORIZONTAL_BAR: &str = "\u{2015}";

    fn thrown(message: &str) -> FormattedError {
        format_error_message(Thrown::Std(&IoError::other(message)))
    }

    fn hint(message: &str) -> Option<String> {
        extract_provider_hint(message)
    }

    #[test]
    fn detects_the_category_from_a_prefix() {
        let formatted = thrown("[authentication_failure] AppError: provider rejected key");
        assert_eq!(formatted.category, "authentication_failure");
        assert!(formatted.short.to_lowercase().contains("credentials"));
    }

    #[test]
    fn keeps_the_detail_verbatim() {
        let formatted = thrown("[invalid_provider_response] AppError: libretranslate: http 400");
        assert_eq!(
            formatted.detail,
            "[invalid_provider_response] AppError: libretranslate: http 400"
        );
    }

    #[test]
    fn appends_the_provider_hint_to_the_friendly_sentence() {
        let formatted = thrown(&format!(
            "[invalid_provider_response] AppError: libretranslate: http 400 {DASH} Visit \
             https://portal.libretranslate.com to get an API key"
        ));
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
    fn falls_back_to_internal_friendly_copy_when_category_is_unknown() {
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
    fn handles_plain_strings_by_using_them_verbatim() {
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
    fn maps_every_defined_category_to_its_friendly_sentence() {
        for category in ErrorCategory::ALL {
            let message = format!("[{}] AppError: synthetic", category.as_id());
            let formatted = thrown(&message);
            assert_eq!(formatted.category, category.as_id());
            assert_eq!(formatted.short, category.friendly_text());
            assert!(formatted.short.chars().count() > 10);
        }
    }

    #[test]
    fn formats_a_core_error_from_its_rendered_line() {
        let error = CoreError::RateLimited(ErrorParts::app(
            "AppError",
            &format!("libretranslate: http 429 {DASH} Too Many Requests"),
        ));
        let formatted = format_error_message(Thrown::Core(&error));
        assert_eq!(formatted.category, "rate_limited");
        assert_eq!(
            formatted.detail,
            format!("[rate_limited] AppError: libretranslate: http 429 {DASH} Too Many Requests")
        );
        assert_eq!(
            formatted.short,
            "Provider rate-limited the request. Wait a moment and retry. Too Many Requests"
        );
    }

    #[test]
    fn keeps_no_trailing_space_when_the_hint_is_empty() {
        let formatted = thrown(&format!("boom {DASH}   "));
        assert_eq!(
            formatted.short,
            "Something went wrong. See details for the underlying error."
        );
        assert_eq!(formatted.detail, format!("boom {DASH}   "));
    }

    #[test]
    fn hint_needs_whitespace_on_both_sides_of_the_em_dash() {
        assert_eq!(
            hint(&format!("http 400 {DASH} Visit example.com")),
            Some("Visit example.com".to_owned())
        );
        assert_eq!(hint(&format!("a{DASH} b")), None);
        assert_eq!(hint(&format!("a {DASH}b")), None);
        assert_eq!(hint(&format!("a {DASH}")), None);
        assert_eq!(hint(&format!("a{DASH}b")), None);
        assert_eq!(hint("a - b"), None);
    }

    #[test]
    fn hint_rejects_other_dashes() {
        assert_eq!(hint(&format!("a {EN_DASH} b")), None);
        assert_eq!(hint(&format!("a {HORIZONTAL_BAR} b")), None);
    }

    #[test]
    fn hint_counts_unicode_whitespace_and_rejects_non_whitespace_at_the_edge() {
        assert_eq!(hint(&format!("a\u{a0}{DASH}\u{a0}b")), Some("b".to_owned()));
        assert_eq!(hint(&format!("a\u{2028}{DASH} b")), Some("b".to_owned()));
        assert_eq!(hint(&format!("a\u{85}{DASH} b")), Some("b".to_owned()));
        assert_eq!(hint(&format!("a\u{feff}{DASH} b")), None);
        assert_eq!(hint(&format!("a\u{200b}{DASH} b")), None);
    }

    #[test]
    fn hint_is_a_single_line_and_a_later_dash_still_counts() {
        assert_eq!(hint(&format!("a {DASH} b\nc")), None);
        assert_eq!(hint(&format!("a\n{DASH} x")), Some("x".to_owned()));
        assert_eq!(
            hint(&format!("a {DASH} b\nc {DASH} d")),
            Some("d".to_owned())
        );
        assert_eq!(
            hint(&format!("a {DASH} b {DASH} c")),
            Some(format!("b {DASH} c"))
        );
    }

    #[test]
    fn hint_is_trimmed_at_its_edges() {
        assert_eq!(hint(&format!("a {DASH}   b  ")), Some("b".to_owned()));
        assert_eq!(hint(&format!("a {DASH}   ")), None);
    }
}
