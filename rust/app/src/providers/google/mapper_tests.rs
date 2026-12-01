use serde_json::json;

use crate::error::{CoreError, ErrorCategory};
use crate::types::js_number::JsNumber;

use super::mapper::{map_google_detection, map_google_languages, map_google_translation};

fn expect_invalid(error: &CoreError, message: &str) {
    assert_eq!(error.category(), ErrorCategory::InvalidProviderResponse);
    assert_eq!(error.error_name(), "AppError");
    assert_eq!(error.parts().message, message);
}

#[test]
fn languages_map_through_normalize_language_ipc_469() {
    let languages = map_google_languages(&json!({
        "data": { "languages": [
            { "language": " zh-TW ", "name": "  Chinese  " },
            { "language": "de" },
            { "language": "fr", "name": null }
        ] }
    }))
    .unwrap();
    assert_eq!(languages[0].code, "zh-TW");
    assert_eq!(languages[0].name, "Chinese");
    assert_eq!(languages[1].code, "de");
    assert_eq!(languages[1].name, "de");
    assert_eq!(languages[2].name, "fr");
    assert!(languages[0].supports_source && languages[0].supports_target);
}

#[test]
fn empty_language_array_is_not_an_error_ipc_466() {
    let languages = map_google_languages(&json!({ "data": { "languages": [] } })).unwrap();
    assert!(matches!(languages.as_slice(), []));
}

#[test]
fn missing_languages_list_is_the_verbatim_error_mapper_62() {
    for body in [
        json!({}),
        json!({"data": {}}),
        json!({"data": {"languages": "x"}}),
        json!([]),
    ] {
        let error = map_google_languages(&body).unwrap_err();
        expect_invalid(
            &error,
            "google: /v2/languages response missing data.languages",
        );
    }
}

#[test]
fn language_entries_reproduce_the_javascript_typeerrors_mapper_72() {
    let missing = map_google_languages(&json!({"data": {"languages": [{}]}})).unwrap_err();
    assert_eq!(missing.category_id(), "unknown");
    assert_eq!(missing.error_name(), "TypeError");
    assert_eq!(
        missing.parts().message,
        "Cannot read properties of undefined (reading 'trim')"
    );
    let numeric =
        map_google_languages(&json!({"data": {"languages": [{"language": 5}]}})).unwrap_err();
    assert_eq!(
        numeric.parts().message,
        "input.providerCode.trim is not a function"
    );
    let bad_name = map_google_languages(&json!({
        "data": { "languages": [{ "language": "de", "name": 7 }] }
    }))
    .unwrap_err();
    assert_eq!(
        bad_name.parts().message,
        "input.name.trim is not a function"
    );
    let null_entry = map_google_languages(&json!({"data": {"languages": [null]}})).unwrap_err();
    assert_eq!(
        null_entry.parts().message,
        "Cannot read properties of null (reading 'language')"
    );
}

#[test]
fn translation_maps_first_entry_and_optional_detection_mapper_80() {
    let output = map_google_translation(&json!({
        "data": { "translations": [
            { "translatedText": "hola", "detectedSourceLanguage": "en" },
            { "translatedText": "ignored" }
        ] }
    }))
    .unwrap();
    assert_eq!(output.translated_text, "hola");
    assert_eq!(output.detected_source_language.as_deref(), Some("en"));
    assert_eq!(output.provider, "google");
    assert_eq!(output.raw_metadata, None);
}

#[test]
fn truthy_non_string_detection_is_omitted_in_rust_mapper_102() {
    let output = map_google_translation(&json!({
        "data": { "translations": [{ "translatedText": "x", "detectedSourceLanguage": 42 }] }
    }))
    .unwrap();
    assert_eq!(output.detected_source_language, None);
    let empty = map_google_translation(&json!({
        "data": { "translations": [{ "translatedText": "", "detectedSourceLanguage": "" }] }
    }))
    .unwrap();
    assert_eq!(empty.translated_text, "");
    assert_eq!(empty.detected_source_language, None);
}

#[test]
fn missing_translation_fields_are_verbatim_errors_mapper_83() {
    expect_invalid(
        &map_google_translation(&json!({"data": {"translations": []}})).unwrap_err(),
        "google: /v2 response missing data.translations",
    );
    expect_invalid(
        &map_google_translation(&json!({})).unwrap_err(),
        "google: /v2 response missing data.translations",
    );
    expect_invalid(
        &map_google_translation(&json!({"data": {"translations": [null]}})).unwrap_err(),
        "google: /v2 translation entry missing translatedText",
    );
    expect_invalid(
        &map_google_translation(&json!({
            "data": { "translations": [{ "translatedText": 5 }] }
        }))
        .unwrap_err(),
        "google: /v2 translation entry missing translatedText",
    );
}

#[test]
fn detection_uses_only_the_first_cell_of_the_first_row_mapper_109() {
    let result = map_google_detection(&json!({
        "data": { "detections": [
            [ { "language": "en", "confidence": 0.9 }, { "language": "de" } ],
            [ { "language": "it" } ]
        ] }
    }))
    .unwrap();
    assert_eq!(result.detected_language, "en");
    assert_eq!(result.confidence, Some(JsNumber::new(0.9)));
}

#[test]
fn detection_omits_non_number_confidence_mapper_135() {
    for confidence in [json!("high"), json!(null), json!(true)] {
        let result = map_google_detection(&json!({
            "data": { "detections": [[{ "language": "en", "confidence": confidence }]] }
        }))
        .unwrap();
        assert_eq!(result.confidence, None, "case: {confidence}");
    }
}

#[test]
fn detection_errors_are_verbatim_mapper_112() {
    expect_invalid(
        &map_google_detection(&json!({"data": {}})).unwrap_err(),
        "google: /v2/detect response missing detections",
    );
    expect_invalid(
        &map_google_detection(&json!({"data": {"detections": []}})).unwrap_err(),
        "google: /v2/detect response missing detections",
    );
    expect_invalid(
        &map_google_detection(&json!({"data": {"detections": [[]]}})).unwrap_err(),
        "google: /v2/detect row empty",
    );
    expect_invalid(
        &map_google_detection(&json!({"data": {"detections": [{}]}})).unwrap_err(),
        "google: /v2/detect row empty",
    );
    expect_invalid(
        &map_google_detection(&json!({"data": {"detections": [[null]]}})).unwrap_err(),
        "google: /v2/detect row missing language",
    );
    expect_invalid(
        &map_google_detection(&json!({
            "data": { "detections": [[{ "language": 7 }]] }
        }))
        .unwrap_err(),
        "google: /v2/detect row missing language",
    );
}
