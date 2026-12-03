use std::sync::Arc;
use std::time::Duration;

use crate::http::server_script::ScriptedResponse;
use crate::types::translation::{SourceLanguageSelection, TranslationInput};

use super::{
    CLOSED_PORT_ENDPOINT, GOOGLE_LANGUAGES, GOOGLE_LANGUAGES_WITH_FRENCH, GOOGLE_TRANSLATE_HOLA,
    LIBRE_TRANSLATE_HOLA, TwoProviders, wait_request_count,
};

#[tokio::test(flavor = "multi_thread")]
async fn checking_an_inactive_provider_leaves_the_active_provider_running() {
    let harness = TwoProviders::new().await;
    harness.switch_to_google().await;
    harness.switch_to_libre().await;

    let selection_before = harness.selection_state();

    harness
        .google
        .push_response(ScriptedResponse::status(200).json(GOOGLE_LANGUAGES_WITH_FRENCH));
    let checked = harness.check("google").await.expect("check answers");
    assert_eq!(checked.error, None);
    assert_eq!(checked.language_count, 3);
    assert!(checked.capabilities.text_translation);
    assert!(checked.capabilities.language_detection);
    assert!(checked.capabilities.supported_languages_discovery);
    assert!(!checked.capabilities.document_translation);

    assert_eq!(harness.google.request_count(), 2);
    assert_eq!(harness.libre.request_count(), 2);
    assert_eq!(harness.cached_languages("google").await.len(), 2);
    assert_eq!(harness.cached_languages("libretranslate").await.len(), 2);
    assert_eq!(harness.google.request_count(), 2);
    assert_eq!(harness.libre.request_count(), 2);
    assert_eq!(harness.selection_state(), selection_before);

    harness
        .libre
        .push_response(ScriptedResponse::status(200).json(LIBRE_TRANSLATE_HOLA));
    let output = harness
        .translate_hola()
        .await
        .expect("the active provider answers");
    assert_eq!(output.translated_text, "Hola");
    assert_eq!(harness.libre.request_count(), 3);
    assert_eq!(harness.google.request_count(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_check_during_a_translation_in_flight_leaves_its_result_alone() {
    let harness = TwoProviders::new().await;
    harness.switch_to_libre().await;

    harness.libre.push_response(
        ScriptedResponse::status(200)
            .json(LIBRE_TRANSLATE_HOLA)
            .delay(Duration::from_millis(500)),
    );
    let translating_core = Arc::clone(&harness.core);
    let in_flight = tokio::spawn(async move {
        let input = TranslationInput {
            text: "hello".to_owned(),
            source: SourceLanguageSelection::Auto,
            target_language: "es".to_owned(),
            format: None,
        };
        translating_core.translate(&input).await
    });
    wait_request_count(&harness.libre, 3).await;

    harness
        .google
        .push_response(ScriptedResponse::status(200).json(GOOGLE_LANGUAGES));
    let checked = harness
        .check("google")
        .await
        .expect("the check completes while the translation runs");
    assert_eq!(checked.error, None);
    assert_eq!(checked.language_count, 2);

    let output = in_flight
        .await
        .expect("task")
        .expect("translate")
        .expect("the in-flight result is kept");
    assert_eq!(output.translated_text, "Hola");
    assert_eq!(harness.google.request_count(), 1);
    assert_eq!(harness.libre.request_count(), 3);
}

#[tokio::test]
async fn a_failing_check_reports_the_error_text_and_changes_nothing() {
    let harness = TwoProviders::new().await;
    harness.switch_to_google().await;
    let selection_before = harness.selection_state();

    harness.point_libre_at_a_closed_port();
    let persisted =
        std::fs::read_to_string(harness.dir.path().join("settings.json")).expect("settings file");
    assert!(
        persisted.contains(CLOSED_PORT_ENDPOINT),
        "the check builds the adapter from the saved settings, which now hold a closed endpoint"
    );
    let checked = harness
        .check("libretranslate")
        .await
        .expect("the failing check answers in band");
    assert_eq!(checked.language_count, 0);
    assert!(!checked.capabilities.text_translation);
    assert!(!checked.capabilities.language_detection);
    assert!(!checked.capabilities.supported_languages_discovery);
    assert!(!checked.capabilities.document_translation);
    let error_text = checked.error.expect("error text from the closed endpoint");
    assert!(
        error_text.starts_with("libretranslate: network error"),
        "got: {error_text}"
    );

    assert_eq!(harness.selection_state(), selection_before);
    assert_eq!(harness.cached_languages("google").await.len(), 2);
    harness
        .google
        .push_response(ScriptedResponse::status(200).json(GOOGLE_TRANSLATE_HOLA));
    let output = harness
        .translate_hola()
        .await
        .expect("the active provider answers");
    assert_eq!(output.translated_text, "Hola");
    assert_eq!(harness.google.request_count(), 2);
    assert_eq!(harness.libre.request_count(), 0);
}
