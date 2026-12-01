mod ffi_support;

use std::sync::Arc;

use ffi_support::{EventRecorder, open_core, translation_input};
use opentranslate_core::error::CoreError;
use opentranslate_ffi::format_error;
use opentranslate_ffi::records::{
    FfiLanguageListRequest, FfiProviderSwitchRequest, FfiSettingsPatch,
};

#[test]
fn provider_language_and_translation_groups_map_an_unreachable_endpoint_to_a_typed_error() {
    let recorder = Arc::new(EventRecorder::default());
    let (_temp, core) = open_core("providers", recorder);
    let runtime = tokio::runtime::Runtime::new().expect("runtime for the async surface");

    let missing_adapter = runtime
        .block_on(core.translate(translation_input()))
        .expect_err("no adapter has been switched to yet");
    let CoreError::InternalAppError(parts) = &missing_adapter else {
        panic!("internal_app_error expected, got {missing_adapter:?}");
    };
    assert_eq!(
        parts.message,
        "no active provider adapter \u{2014} call setAdapter before translate"
    );

    let listed = core.providers_list();
    let ids: Vec<&str> = listed
        .iter()
        .map(|descriptor| descriptor.id.as_str())
        .collect();
    assert_eq!(ids, ["google", "libretranslate"]);
    let google = listed
        .iter()
        .find(|descriptor| descriptor.id == "google")
        .expect("google listed");
    let dependency = google
        .settings_fields
        .iter()
        .find(|field| field.key == "credentialsJsonPath")
        .expect("credentials field")
        .depends_on
        .as_ref()
        .expect("depends_on");
    assert_eq!(dependency.key, "authMode");
    assert_eq!(dependency.equals, r#""service-account""#);

    runtime
        .block_on(core.settings_update(FfiSettingsPatch {
            app: None,
            providers: Some(r#"{"libretranslate":{"endpoint":"http://127.0.0.1:9"}}"#.to_owned()),
        }))
        .expect("endpoint pointed at a closed local port");

    let response = runtime
        .block_on(core.provider_switch(FfiProviderSwitchRequest {
            provider_id: "libretranslate".to_owned(),
        }))
        .expect("a failing provider switch answers in-band");
    assert!(response.languages.is_empty());
    assert!(!response.capabilities.text_translation);
    let error_text = response.error.expect("failure carried in the response");
    assert!(
        error_text.starts_with("libretranslate: network error"),
        "got: {error_text}"
    );

    let list_error = runtime
        .block_on(core.language_list(FfiLanguageListRequest {
            provider_id: "libretranslate".to_owned(),
        }))
        .expect_err("live refresh fails");
    let CoreError::EndpointUnreachable(parts) = &list_error else {
        panic!("endpoint_unreachable expected, got {list_error:?}");
    };
    assert_eq!(list_error.category_id(), "endpoint_unreachable");
    assert_eq!(list_error.error_name(), "AppError");
    assert_eq!(parts.name, "AppError");
    assert_eq!(parts.app_text, "libretranslate: network error \u{2014} ");
    assert_eq!(
        parts.message,
        format!(
            "{}{}",
            parts.app_text,
            parts.detail.as_deref().expect("detail")
        )
    );
    let formatted = format_error(list_error.clone());
    assert_eq!(formatted.category, "endpoint_unreachable");
    assert!(
        formatted
            .short
            .contains("Could not reach the translation provider.")
    );

    let translate_error = runtime
        .block_on(core.translate(translation_input()))
        .expect_err("translate reaches the same closed port");
    assert!(
        matches!(&translate_error, CoreError::EndpointUnreachable(_)),
        "got: {translate_error:?}"
    );

    let detect_error = runtime
        .block_on(core.detect("Bonjour".to_owned()))
        .expect_err("detect reaches the same closed port");
    assert!(
        matches!(&detect_error, CoreError::EndpointUnreachable(_)),
        "got: {detect_error:?}"
    );

    core.translate_cancel();
}
