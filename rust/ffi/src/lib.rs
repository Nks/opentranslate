uniffi::setup_scaffolding!();

mod convert;
mod deps;
mod object;
mod quick_translate;
pub mod records;
mod runtime;

pub use object::CoreObject;

use opentranslate_core::error::{ErrorParts, Thrown, format_error_category, format_error_message};
use opentranslate_core::types::quick_translate::ParsedShortcut;
use opentranslate_core::{CoreError, FormattedError};

#[uniffi::export]
#[must_use]
pub fn app_get_version() -> String {
    opentranslate_core::version().to_string()
}

#[uniffi::export]
#[must_use]
pub fn app_get_platform() -> String {
    deps::current_platform().as_str().to_owned()
}

#[uniffi::export]
#[must_use]
#[allow(clippy::needless_pass_by_value)]
pub fn format_error(error: CoreError) -> FormattedError {
    format_error_message(Thrown::Core(&error))
}

#[uniffi::export]
#[must_use]
#[allow(clippy::needless_pass_by_value)]
pub fn error_category_label(category_id: String) -> String {
    format_error_category(&category_id).to_owned()
}

/// Splits a quick-translate accelerator into its parts for `platform`.
///
/// # Errors
/// The shipped rejection text as an `unknown` error when the accelerator is
/// not grammatical.
#[uniffi::export]
#[allow(clippy::needless_pass_by_value)]
pub fn parse_quick_translate_shortcut(
    accelerator: String,
    platform: String,
) -> Result<ParsedShortcut, CoreError> {
    opentranslate_core::parse_quick_translate_shortcut(&accelerator, &platform)
        .map_err(|message| CoreError::Unknown(ErrorParts::app("Error", &message)))
}

/// Validation messages for a quick-translate accelerator: empty when it
/// parses for `platform`, one shipped rejection text otherwise.
#[uniffi::export]
#[must_use]
#[allow(clippy::needless_pass_by_value)]
pub fn validate_quick_translate_shortcut(accelerator: String, platform: String) -> Vec<String> {
    opentranslate_core::validate_quick_translate_shortcut(&accelerator, &platform)
}

/// Renders a quick-translate accelerator with the display glyphs of
/// `platform`; an accelerator that does not parse renders raw.
#[uniffi::export]
#[must_use]
#[allow(clippy::needless_pass_by_value)]
pub fn format_shortcut_for_display(accelerator: String, platform: String) -> String {
    opentranslate_core::format_shortcut_for_display(&accelerator, &platform)
}

#[cfg(test)]
mod tests {
    use super::{app_get_platform, app_get_version, error_category_label, format_error};
    use opentranslate_core::{CoreError, ErrorParts};

    #[test]
    fn app_get_version_matches_core_version() {
        assert_eq!(app_get_version(), opentranslate_core::version());
    }

    #[test]
    fn app_get_platform_gives_the_node_spelling_of_the_build_target() {
        let expected = if cfg!(target_os = "macos") {
            "darwin"
        } else {
            "linux"
        };
        assert_eq!(app_get_platform(), expected);
    }

    #[test]
    fn format_error_renders_the_category_of_a_core_error() {
        let error = CoreError::RateLimited(ErrorParts::app(
            "AppError",
            "libretranslate: http 429 \u{2014} Too Many Requests",
        ));
        let formatted = format_error(error);
        assert_eq!(formatted.category, "rate_limited");
        assert!(
            formatted
                .short
                .contains("Provider rate-limited the request. Wait a moment and retry.")
        );
    }

    #[test]
    fn category_label_lookup_covers_known_and_unknown_ids() {
        assert_eq!(
            error_category_label("rate_limited".to_owned()),
            "Rate limited"
        );
        assert_eq!(error_category_label("nope".to_owned()), "Unknown error");
    }
}
