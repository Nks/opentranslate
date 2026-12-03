mod ffi_support;

use std::sync::Arc;

use ffi_support::{EventRecorder, open_core, translation_input};
use opentranslate_core::error::CoreError;
use opentranslate_ffi::records::{FfiLanguageListRequest, FfiSettingsPatch};

#[test]
fn provider_check_answers_in_band_without_installing_or_caching_anything() {
    let recorder = Arc::new(EventRecorder::default());
    let (_temp, core) = open_core("provider-check", recorder);
    let runtime = tokio::runtime::Runtime::new().expect("runtime for the async surface");

    let unknown = runtime
        .block_on(core.provider_check("deepl".to_owned()))
        .expect_err("an unknown provider id throws");
    let CoreError::InternalAppError(parts) = &unknown else {
        panic!("internal_app_error expected, got {unknown:?}");
    };
    assert_eq!(unknown.category_id(), "internal_app_error");
    assert_eq!(unknown.error_name(), "AppError");
    assert_eq!(parts.message, "unknown provider \"deepl\"");

    runtime
        .block_on(core.settings_update(FfiSettingsPatch {
            app: None,
            providers: Some(r#"{"libretranslate":{"endpoint":"http://127.0.0.1:9"}}"#.to_owned()),
        }))
        .expect("endpoint pointed at a closed local port");

    let checked = runtime
        .block_on(core.provider_check("libretranslate".to_owned()))
        .expect("a failing check answers in-band");
    assert_eq!(checked.language_count, 0);
    assert!(!checked.capabilities.text_translation);
    assert!(!checked.capabilities.language_detection);
    assert!(!checked.capabilities.supported_languages_discovery);
    assert!(!checked.capabilities.document_translation);
    let error_text = checked.error.expect("failure carried in the response");
    assert!(
        error_text.starts_with("libretranslate: network error"),
        "got: {error_text}"
    );

    let missing_adapter = runtime
        .block_on(core.translate(translation_input()))
        .expect_err("the check installed no adapter");
    let CoreError::InternalAppError(parts) = &missing_adapter else {
        panic!("internal_app_error expected, got {missing_adapter:?}");
    };
    assert_eq!(
        parts.message,
        "no active provider adapter \u{2014} call setAdapter before translate"
    );

    let listed = runtime
        .block_on(core.language_list(FfiLanguageListRequest {
            provider_id: "libretranslate".to_owned(),
        }))
        .expect("the check cached no languages");
    assert!(listed.is_empty());
}
