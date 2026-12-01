use super::mapper::{
    map_libre_detection, map_libre_file_formats, map_libre_file_translation, map_libre_languages,
    map_libre_translation, to_libre_source_code,
};
use crate::error::ErrorCategory;
use crate::types::js_number::JsNumber;
use crate::types::translation::SourceLanguageSelection;
use serde_json::json;

fn invalid_message(reason: &str) -> String {
    format!("libretranslate: {reason}")
}

#[test]
fn languages_normalize_in_provider_order_mapper_54() {
    let languages = map_libre_languages(&json!([
        { "code": "en", "name": "English", "targets": ["de", "fr"] },
        { "code": "de", "name": "German", "targets": ["en"] },
    ]))
    .unwrap();
    assert_eq!(languages.len(), 2);
    assert_eq!(languages[0].code, "en");
    assert_eq!(languages[0].provider_code, "en");
    assert!(languages[0].supports_source);
    assert!(languages[0].supports_target);
}

#[test]
fn empty_targets_means_no_target_support_mapper_62() {
    let languages =
        map_libre_languages(&json!([{ "code": "xx", "name": "Test", "targets": [] }])).unwrap();
    assert!(!languages[0].supports_target);
    let without = map_libre_languages(&json!([{ "code": "xx", "name": "Test" }])).unwrap();
    assert!(without[0].supports_target);
    let disabled =
        map_libre_languages(&json!([{ "code": "xx", "name": "T", "targets": false }])).unwrap();
    assert!(disabled[0].supports_target);
    let other =
        map_libre_languages(&json!([{ "code": "xx", "name": "T", "targets": {} }])).unwrap();
    assert!(!other[0].supports_target);
}

#[test]
fn targets_shapes_answer_the_javascript_expression() {
    for (targets, allowed) in [
        (json!(null), true),
        (json!(false), true),
        (json!(true), false),
        (json!(""), true),
        (json!("en"), true),
        (json!("0"), true),
        (json!(0), true),
        (json!(42), false),
        (json!([]), false),
        (json!(["de"]), true),
        (json!({}), false),
    ] {
        let languages =
            map_libre_languages(&json!([{ "code": "xx", "name": "T", "targets": targets }]))
                .unwrap();
        assert_eq!(languages[0].supports_target, allowed, "targets {targets}");
    }
}

#[test]
fn non_array_languages_reject_verbatim_mapper_55() {
    let error = map_libre_languages(&json!("not-an-array")).unwrap_err();
    assert_eq!(error.category(), ErrorCategory::InvalidProviderResponse);
    assert_eq!(error.error_name(), "AppError");
    assert_eq!(
        error.parts().message,
        invalid_message("/languages response must be an array")
    );
}

#[test]
fn garbage_language_entries_surface_the_v8_type_error() {
    let missing_code = map_libre_languages(&json!([{ "name": "English" }])).unwrap_err();
    assert_eq!(missing_code.category_id(), "unknown");
    assert_eq!(missing_code.error_name(), "TypeError");
    assert_eq!(
        missing_code.parts().message,
        "Cannot read properties of undefined (reading 'trim')"
    );
    assert_eq!(missing_code.parts().app_text, "");
    let null_code = map_libre_languages(&json!([{ "code": null, "name": "E" }])).unwrap_err();
    assert_eq!(
        null_code.parts().message,
        "Cannot read properties of null (reading 'trim')"
    );
    let number_code = map_libre_languages(&json!([{ "code": 7, "name": "E" }])).unwrap_err();
    assert_eq!(
        number_code.parts().message,
        "input.providerCode.trim is not a function"
    );
    let number_name = map_libre_languages(&json!([{ "code": "en", "name": 7 }])).unwrap_err();
    assert_eq!(
        number_name.parts().message,
        "input.name.trim is not a function"
    );
    let null_entry = map_libre_languages(&json!([null])).unwrap_err();
    assert_eq!(
        null_entry.parts().message,
        "Cannot read properties of null (reading 'code')"
    );
}

#[test]
fn blank_language_fields_reject_with_the_plain_error_ipc_626() {
    let error = map_libre_languages(&json!([{ "code": "  ", "name": "English" }])).unwrap_err();
    assert_eq!(error.error_name(), "Error");
    assert_eq!(
        error.parts().message,
        "normalizeLanguage: providerCode must be non-empty"
    );
    let name = map_libre_languages(&json!([{ "code": "en", "name": "" }])).unwrap_err();
    assert_eq!(
        name.parts().message,
        "normalizeLanguage: name must be non-empty"
    );
}

#[test]
fn blank_provider_code_rejects_before_the_name_is_read() {
    for entry in [
        json!({ "code": "  " }),
        json!({ "code": "  ", "name": null }),
        json!({ "code": "  ", "name": 7 }),
    ] {
        let error = map_libre_languages(&json!([entry])).unwrap_err();
        assert_eq!(error.error_name(), "Error", "entry {entry}");
        assert_eq!(
            error.parts().message,
            "normalizeLanguage: providerCode must be non-empty"
        );
    }
}

#[test]
fn detection_picks_the_first_row_with_optional_confidence_mapper_70() {
    let result = map_libre_detection(&json!([
        { "language": "en", "confidence": 0.9 },
        { "language": "de", "confidence": 0.1 },
    ]))
    .unwrap();
    assert_eq!(result.detected_language, "en");
    assert_eq!(result.confidence, Some(JsNumber::new(0.9)));
    let plain = map_libre_detection(&json!([{ "language": "en" }])).unwrap();
    assert_eq!(plain.confidence, None);
    let numeric = map_libre_detection(&json!([{ "language": "en", "confidence": 1 }])).unwrap();
    assert_eq!(numeric.confidence, Some(JsNumber::new(1.0)));
}

#[test]
fn detection_rejects_empty_rows_and_missing_language_mapper_73() {
    let empty = map_libre_detection(&json!([])).unwrap_err();
    assert_eq!(
        empty.parts().message,
        invalid_message("/detect response must be a non-empty array")
    );
    let not_array = map_libre_detection(&json!({})).unwrap_err();
    assert_eq!(
        not_array.parts().message,
        invalid_message("/detect response must be a non-empty array")
    );
    for bad in [
        json!([{ "language": "" }]),
        json!([{ "language": 7 }]),
        json!([null]),
    ] {
        let error = map_libre_detection(&bad).unwrap_err();
        assert_eq!(error.category(), ErrorCategory::InvalidProviderResponse);
        assert_eq!(
            error.parts().message,
            invalid_message("/detect response missing language field")
        );
    }
}

#[test]
fn translation_maps_text_provider_and_detected_source_mapper_98() {
    let output = map_libre_translation(&json!({
        "translatedText": "hola",
        "detectedLanguage": { "language": "en" },
    }))
    .unwrap();
    assert_eq!(output.translated_text, "hola");
    assert_eq!(output.detected_source_language.as_deref(), Some("en"));
    assert_eq!(output.provider, "libretranslate");
    assert_eq!(output.raw_metadata, None);
    let plain = map_libre_translation(&json!({ "translatedText": "hola" })).unwrap();
    assert_eq!(plain.detected_source_language, None);
    let blank_detected = map_libre_translation(&json!({
        "translatedText": "hola",
        "detectedLanguage": { "language": "" },
    }))
    .unwrap();
    assert_eq!(blank_detected.detected_source_language, None);
}

#[test]
fn empty_translated_text_is_an_error_unlike_google_ipc_585() {
    for native in [
        json!({ "translatedText": "" }),
        json!({}),
        json!({ "translatedText": 7 }),
        json!(null),
    ] {
        let error = map_libre_translation(&native).unwrap_err();
        assert_eq!(error.category(), ErrorCategory::InvalidProviderResponse);
        assert_eq!(
            error.parts().message,
            invalid_message("/translate response missing translatedText")
        );
    }
}

#[test]
fn frontend_settings_formats_are_normalized_mapper_121() {
    let formats = map_libre_file_formats(&json!({
        "filesTranslation": true,
        "supportedFilesFormat": [".TXT", "pdf", ".docx", 7],
    }))
    .unwrap();
    assert_eq!(formats, [".txt", ".pdf", ".docx"]);
    let disabled = map_libre_file_formats(&json!({
        "filesTranslation": false,
        "supportedFilesFormat": [".txt"],
    }))
    .unwrap();
    assert_eq!(disabled, Vec::<String>::new());
    let missing = map_libre_file_formats(&json!({})).unwrap();
    assert_eq!(missing, Vec::<String>::new());
    let wrong_type = map_libre_file_formats(&json!({ "supportedFilesFormat": "txt" })).unwrap();
    assert_eq!(wrong_type, Vec::<String>::new());
    let array_root = map_libre_file_formats(&json!(["txt"])).unwrap();
    assert_eq!(array_root, Vec::<String>::new());
}

#[test]
fn non_object_frontend_settings_reject_verbatim_mapper_121() {
    for native in [json!("nope"), json!(7), json!(null)] {
        let error = map_libre_file_formats(&native).unwrap_err();
        assert_eq!(error.category(), ErrorCategory::InvalidProviderResponse);
        assert_eq!(
            error.parts().message,
            invalid_message("/frontend/settings response must be an object")
        );
    }
}

#[test]
fn translated_file_url_must_be_a_non_empty_string_mapper_138() {
    let url = map_libre_file_translation(&json!({ "translatedFileUrl": "http://x/f" })).unwrap();
    assert_eq!(url, "http://x/f");
    for native in [
        json!(null),
        json!({}),
        json!({"translatedFileUrl": ""}),
        json!({"translatedFileUrl": 42}),
    ] {
        let error = map_libre_file_translation(&native).unwrap_err();
        assert_eq!(
            error.parts().message,
            invalid_message("/translate_file response missing translatedFileUrl")
        );
    }
}

#[test]
fn float_zero_targets_allow_target() {
    for targets in [json!(0.0), json!(-0.0)] {
        let languages =
            map_libre_languages(&json!([{ "code": "xx", "name": "T", "targets": targets }]))
                .unwrap();
        assert!(languages[0].supports_target);
    }
}

#[test]
fn source_selection_maps_auto_and_explicit_mapper_50() {
    assert_eq!(to_libre_source_code(&SourceLanguageSelection::Auto), "auto");
    assert_eq!(
        to_libre_source_code(&SourceLanguageSelection::Explicit {
            code: "de".to_owned()
        }),
        "de"
    );
}
