use super::mapper::{
    map_libre_detection, map_libre_file_formats, map_libre_file_translation, map_libre_languages,
    map_libre_translation, to_libre_source_code,
};
use crate::error::ErrorCategory;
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
fn garbage_language_entries_are_invalid_responses() {
    for entry in [
        json!({ "name": "English" }),
        json!({ "code": null, "name": "E" }),
        json!({ "code": 7, "name": "E" }),
        json!({ "code": "en", "name": 7 }),
        json!({ "code": "  " }),
        json!({ "code": "  ", "name": null }),
        json!({ "code": "  ", "name": 7 }),
        json!(["de", "German"]),
        json!(null),
    ] {
        let error = map_libre_languages(&json!([entry])).unwrap_err();
        assert_eq!(
            error.category(),
            ErrorCategory::InvalidProviderResponse,
            "entry {entry}"
        );
        assert_eq!(
            error.parts().message,
            invalid_message("/languages entry missing code or name"),
            "entry {entry}"
        );
    }
}

#[test]
fn blank_language_fields_are_invalid_provider_responses() {
    let code = map_libre_languages(&json!([{ "code": "  ", "name": "English" }])).unwrap_err();
    assert_eq!(code.category(), ErrorCategory::InvalidProviderResponse);
    assert_eq!(code.error_name(), "AppError");
    assert_eq!(
        code.parts().message,
        invalid_message("language without a code")
    );
    let name = map_libre_languages(&json!([{ "code": "en", "name": "" }])).unwrap_err();
    assert_eq!(
        name.parts().message,
        invalid_message("language without a name")
    );
}

#[test]
fn detection_picks_the_first_row_with_optional_confidence_mapper_70() {
    let result = map_libre_detection(&json!([
        { "language": "en", "confidence": 0.9 },
        { "language": "de", "confidence": 0.1 },
    ]))
    .unwrap();
    assert_eq!(result.detected_language, "en");
    assert_eq!(result.confidence, Some(0.9));
    let plain = map_libre_detection(&json!([{ "language": "en" }])).unwrap();
    assert_eq!(plain.confidence, None);
    let numeric = map_libre_detection(&json!([{ "language": "en", "confidence": 1 }])).unwrap();
    assert_eq!(numeric.confidence, Some(1.0));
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
fn frontend_settings_formats_are_trimmed_before_the_extension_rule() {
    let formats = map_libre_file_formats(&json!({
        "filesTranslation": true,
        "supportedFilesFormat": [" .txt ", "\t.PDF\n", "docx ", " \u{feff}rtf"],
    }))
    .unwrap();
    assert_eq!(formats, [".txt", ".pdf", ".docx"]);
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
