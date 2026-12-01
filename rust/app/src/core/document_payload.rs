//! The value checks of the shipped document request schemas
//! (`shared/schemas/document-request.ts`), answered with the channel's
//! invalid-payload texts inside the core: file paths 1 to 4096 characters
//! without NUL, language codes matching the shared regex with the 35
//! character cap. Field shapes (unknown keys, wrong types, the discriminated
//! `sourceLanguage`) are enforced by serde on the request DTOs.

use crate::error::{CoreError, ErrorCategory};
use crate::http::app_message_error;
use crate::types::documents::{DocumentSourceLanguage, DocumentTranslateRequest};

const MAX_FILE_PATH_LENGTH: usize = 4096;
const MAX_LANGUAGE_CODE_LENGTH: usize = 35;
const MAX_LANGUAGE_CODE_SEGMENTS: usize = 4;

const INVALID_TRANSLATE_PAYLOAD: &str = "document:translate: invalid request payload";

pub(super) fn assert_translate_payload(
    request: &DocumentTranslateRequest,
) -> Result<(), CoreError> {
    let source_is_valid = match &request.source_language {
        DocumentSourceLanguage::Auto(_) => true,
        DocumentSourceLanguage::Explicit(explicit) => is_valid_language_code(&explicit.code),
    };
    if is_valid_file_path(&request.file_path)
        && source_is_valid
        && is_valid_language_code(&request.target_language)
    {
        return Ok(());
    }
    Err(app_message_error(
        ErrorCategory::InternalAppError,
        INVALID_TRANSLATE_PAYLOAD,
    ))
}

pub(super) fn is_valid_file_path(file_path: &str) -> bool {
    !file_path.is_empty()
        && file_path.encode_utf16().count() <= MAX_FILE_PATH_LENGTH
        && !file_path.contains('\u{0}')
}

fn is_valid_language_code(code: &str) -> bool {
    code.chars().count() <= MAX_LANGUAGE_CODE_LENGTH && matches_language_shape(code)
}

fn matches_language_shape(code: &str) -> bool {
    let segments: Vec<&str> = code.split('-').collect();
    if segments.len() > MAX_LANGUAGE_CODE_SEGMENTS {
        return false;
    }
    let Some(base) = segments.first() else {
        return false;
    };
    is_language_base(base) && segments[1..].iter().all(is_language_suffix)
}

fn is_language_base(segment: &&str) -> bool {
    (2..=8).contains(&segment.len()) && segment.bytes().all(|byte| byte.is_ascii_alphabetic())
}

fn is_language_suffix(segment: &&str) -> bool {
    (1..=8).contains(&segment.len()) && segment.bytes().all(|byte| byte.is_ascii_alphanumeric())
}

#[cfg(test)]
mod tests {
    use super::{is_valid_file_path, is_valid_language_code};

    #[test]
    fn the_path_guard_bounds_length_and_rejects_nul() {
        assert!(is_valid_file_path("/a.txt"));
        assert!(is_valid_file_path(&format!("/a/{}", "b".repeat(4093))));
        assert!(!is_valid_file_path(&"x".repeat(4097)));
        assert!(!is_valid_file_path(""));
        assert!(!is_valid_file_path("/a\u{0}b.txt"));
    }

    #[test]
    fn the_path_guard_counts_utf16_units_like_javascript() {
        assert!(is_valid_file_path(&format!(
            "/{}x",
            "\u{1F600}".repeat(2047)
        )));
        assert!(!is_valid_file_path(&format!(
            "/{}",
            "\u{1F600}".repeat(2048)
        )));
    }

    #[test]
    fn the_language_guard_matches_the_shared_regex_and_cap() {
        for code in [
            "en",
            "abcdefgh",
            "de-DE",
            "zh-Hans-CN",
            "abcdefgh-abcdefgh-abcdefgh-abcdefgh",
        ] {
            assert!(is_valid_language_code(code), "{code}");
        }
        for code in [
            "e",
            "abcdefghi",
            "en-",
            "-en",
            "en--US",
            "../../ru",
            "en_US",
            "E2",
            "en-US-ox-9x-z",
            &"a".repeat(36),
        ] {
            assert!(!is_valid_language_code(code), "{code}");
        }
    }
}
