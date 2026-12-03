use super::CoreError;
use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "ffi", derive(uniffi::Record))]
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FormattedError {
    pub short: String,
    pub detail: String,
    pub category: String,
}

const PROVIDER_HINT_SEPARATOR: char = '\u{2014}';

#[must_use]
pub fn format_error_message(error: &CoreError) -> FormattedError {
    let message = error.message();
    let friendly = error.category().friendly_text();
    let short = extract_provider_hint(message)
        .map_or_else(|| friendly.to_owned(), |hint| format!("{friendly} {hint}"));
    FormattedError {
        short,
        detail: message.to_owned(),
        category: error.category_id().to_owned(),
    }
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
    use crate::error::{CoreError, ErrorCategory};

    const DASH: &str = "\u{2014}";
    const EN_DASH: &str = "\u{2013}";
    const HORIZONTAL_BAR: &str = "\u{2015}";

    fn formatted(category: ErrorCategory, message: &str) -> FormattedError {
        format_error_message(&CoreError::new(category, message.to_owned()))
    }

    fn internal(message: &str) -> FormattedError {
        formatted(ErrorCategory::InternalAppError, message)
    }

    fn hint(message: &str) -> Option<String> {
        extract_provider_hint(message)
    }

    #[test]
    fn keeps_the_detail_as_the_plain_message() {
        let formatted = formatted(
            ErrorCategory::InvalidProviderResponse,
            "libretranslate: http 400",
        );
        assert_eq!(formatted.detail, "libretranslate: http 400");
    }

    #[test]
    fn appends_the_provider_hint_to_the_friendly_sentence() {
        let formatted = formatted(
            ErrorCategory::InvalidProviderResponse,
            &format!(
                "libretranslate: http 400 {DASH} Visit https://portal.libretranslate.com to get \
                 an API key"
            ),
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
    fn gives_the_internal_friendly_copy_and_id_for_a_read_only_block() {
        let blocked = CoreError::settings_read_only(
            "Settings can't be saved: they were written by a newer version of OpenTranslate. \
             schemaVersion 2"
                .to_owned(),
        );
        let formatted = format_error_message(&blocked);
        assert_eq!(formatted.category, "internal_app_error");
        assert!(
            formatted
                .short
                .to_lowercase()
                .contains("something went wrong")
        );
        assert!(formatted.detail.starts_with("Settings can't be saved:"));
    }

    #[test]
    fn maps_every_defined_category_to_its_friendly_sentence() {
        for category in ErrorCategory::ALL {
            let formatted = formatted(category, "synthetic");
            assert_eq!(formatted.category, category.as_id());
            assert_eq!(formatted.short, category.friendly_text());
            assert!(formatted.short.chars().count() > 10);
        }
    }

    #[test]
    fn formats_a_rate_limited_error_with_its_provider_hint() {
        let error = CoreError::new(
            ErrorCategory::RateLimited,
            format!("libretranslate: http 429 {DASH} Too Many Requests"),
        );
        let formatted = format_error_message(&error);
        assert_eq!(formatted.category, "rate_limited");
        assert_eq!(
            formatted.detail,
            format!("libretranslate: http 429 {DASH} Too Many Requests")
        );
        assert_eq!(
            formatted.short,
            "Provider rate-limited the request. Wait a moment and retry. Too Many Requests"
        );
    }

    #[test]
    fn keeps_no_trailing_space_when_the_hint_is_empty() {
        let formatted = internal(&format!("boom {DASH}   "));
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
