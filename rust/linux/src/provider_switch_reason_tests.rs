use super::unavailable_reason;
use crate::copy;
use opentranslate_core::types::providers::{
    ProviderCapabilities, ProviderSwitchResponse, Selection,
};
use opentranslate_core::types::translation::SourceLanguageSelection;

fn response(text_translation: bool, error: Option<&str>) -> ProviderSwitchResponse {
    ProviderSwitchResponse {
        languages: Vec::new(),
        capabilities: ProviderCapabilities {
            text_translation,
            language_detection: true,
            supported_languages_discovery: true,
            document_translation: false,
        },
        selection: Selection {
            source: SourceLanguageSelection::Auto,
            target: None,
        },
        error: error.map(str::to_owned),
    }
}

#[test]
fn a_text_capable_response_is_never_reported_unavailable() {
    assert_eq!(unavailable_reason(&response(true, None)), None);
    assert_eq!(
        unavailable_reason(&response(true, Some("soft provider note"))),
        None
    );
}

#[test]
fn an_uncapable_response_reports_its_error_or_the_unsupported_copy() {
    assert_eq!(
        unavailable_reason(&response(false, Some("endpoint down"))).as_deref(),
        Some("endpoint down")
    );
    assert_eq!(
        unavailable_reason(&response(false, None)).as_deref(),
        Some(copy::TEXT_TRANSLATION_UNSUPPORTED)
    );
}
