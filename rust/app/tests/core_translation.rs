mod core_support;

use std::sync::Arc;

use core_support::fake_provider::Reply;
use core_support::{
    TRANSLATE_HOLA, both_providers, provider_harness, switch_libre_ok, translate_input,
};
use opentranslate_core::core::Core;
use opentranslate_core::types::translation::{
    SourceLanguageSelection, TranslationInput, TranslationOutput,
};
use serde_json::json;
use tokio::sync::oneshot;

const DETECT_ES: &str = r#"[{"language":"es","confidence":0.9}]"#;

fn gated_translate(reply: &str, release: oneshot::Receiver<()>) -> Reply {
    Reply::json(200, reply).gated(release)
}

fn spawn_translate(
    core: Arc<Core>,
    input: TranslationInput,
) -> tokio::task::JoinHandle<Option<TranslationOutput>> {
    tokio::spawn(async move { core.translate(&input).await.unwrap() })
}

#[tokio::test]
async fn providers_list_returns_the_registered_pair_without_http() {
    let harness = provider_harness(vec![], both_providers).await;
    let descriptors = harness.core.providers_list();
    let ids: Vec<&str> = descriptors
        .iter()
        .map(|descriptor| descriptor.id.as_str())
        .collect();
    assert_eq!(ids, ["google", "libretranslate"]);
    assert_eq!(descriptors[0].display_name, "Google Cloud Translation");
    assert_eq!(descriptors[1].display_name, "LibreTranslate");
    assert_eq!(harness.provider.request_count(), 0);
    assert_eq!(harness.reads(), Vec::<String>::new());
}

#[tokio::test]
async fn switch_libretranslate_loads_languages_then_probes_settings() {
    let harness = provider_harness(vec![], both_providers).await;
    let response = switch_libre_ok(&harness).await;
    assert_eq!(response.error, None);
    let codes: Vec<&str> = response
        .languages
        .iter()
        .map(|language| language.code.as_str())
        .collect();
    assert_eq!(codes, ["en", "es"]);
    assert!(response.capabilities.text_translation);
    assert!(response.capabilities.document_translation);
    assert_eq!(
        serde_json::to_value(&response.selection).unwrap(),
        json!({ "source": { "mode": "auto" }, "target": null })
    );
    assert_eq!(
        harness.provider.paths(),
        ["/languages".to_owned(), "/frontend/settings".to_owned()]
    );
    assert_eq!(harness.reads(), Vec::<String>::new());
    let wire = serde_json::to_value(&response).unwrap();
    assert_eq!(wire["error"], json!(null));
    assert!(
        serde_json::to_string(&response)
            .unwrap()
            .contains("\"error\":null")
    );
}

#[tokio::test]
async fn translate_sends_the_ordered_libre_form_and_appends_the_key() {
    let harness = provider_harness(vec![], both_providers).await;
    core_support::store_secret(&harness.core, "libretranslate", "secret 1");
    switch_libre_ok(&harness).await;
    harness.provider.push(Reply::json(200, TRANSLATE_HOLA));
    let input = translate_input("Hello world");
    let explicit = TranslationInput {
        text: "Hello world".to_owned(),
        source: SourceLanguageSelection::Explicit {
            code: "en".to_owned(),
        },
        target_language: "es".to_owned(),
        format: None,
    };
    assert!(explicit.format.is_none());
    let output = harness.core.translate(&input).await.unwrap().unwrap();
    assert_eq!(output.provider, "libretranslate");
    assert_eq!(output.translated_text, "Hola");
    assert_eq!(output.raw_metadata, None);
    assert_eq!(output.detected_source_language, None);
    assert_eq!(
        harness.provider.bodies()[2],
        "q=Hello+world&source=auto&target=es&format=text&api_key=secret+1"
    );
    harness.provider.push(Reply::json(200, TRANSLATE_HOLA));
    harness.core.translate(&explicit).await.unwrap().unwrap();
    assert_eq!(
        harness.provider.bodies()[3],
        "q=Hello+world&source=en&target=es&format=text&api_key=secret+1"
    );
    assert_eq!(harness.reads().len(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_superseded_translate_resolves_none_after_its_request_completes() {
    let harness = provider_harness(vec![], both_providers).await;
    switch_libre_ok(&harness).await;
    let (first_tx, first_rx) = oneshot::channel();
    let (second_tx, second_rx) = oneshot::channel();
    harness
        .provider
        .push(gated_translate(TRANSLATE_HOLA, first_rx));
    harness
        .provider
        .push(gated_translate(r#"{"translatedText":"Salut"}"#, second_rx));
    let first = spawn_translate(Arc::clone(&harness.core), translate_input("first"));
    harness.provider.wait_for_requests(3).await;
    let second = spawn_translate(Arc::clone(&harness.core), translate_input("second"));
    harness.provider.wait_for_requests(4).await;
    first_tx.send(()).unwrap();
    second_tx.send(()).unwrap();
    assert!(first.await.unwrap().is_none());
    assert_eq!(second.await.unwrap().unwrap().translated_text, "Salut");
    assert_eq!(harness.provider.request_count(), 4);
    assert_eq!(
        harness.provider.bodies()[2..],
        [
            "q=first&source=auto&target=es&format=text".to_owned(),
            "q=second&source=auto&target=es&format=text".to_owned(),
        ]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn cancel_lets_the_in_flight_request_finish_as_none_and_a_newer_one_wins() {
    let harness = provider_harness(vec![], both_providers).await;
    switch_libre_ok(&harness).await;
    let (stale_tx, stale_rx) = oneshot::channel();
    let (winner_tx, winner_rx) = oneshot::channel();
    harness
        .provider
        .push(gated_translate(TRANSLATE_HOLA, stale_rx));
    harness
        .provider
        .push(gated_translate(TRANSLATE_HOLA, winner_rx));
    let stale = spawn_translate(Arc::clone(&harness.core), translate_input("stale"));
    harness.provider.wait_for_requests(3).await;
    harness.core.translate_cancel();
    let winner = spawn_translate(Arc::clone(&harness.core), translate_input("winner"));
    harness.provider.wait_for_requests(4).await;
    stale_tx.send(()).unwrap();
    winner_tx.send(()).unwrap();
    assert!(stale.await.unwrap().is_none());
    assert_eq!(winner.await.unwrap().unwrap().translated_text, "Hola");
    assert_eq!(harness.provider.request_count(), 4);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_superseded_translate_that_fails_at_the_adapter_resolves_none() {
    let harness = provider_harness(vec![], both_providers).await;
    switch_libre_ok(&harness).await;
    let (first_tx, first_rx) = oneshot::channel();
    let (second_tx, second_rx) = oneshot::channel();
    harness
        .provider
        .push(Reply::json(401, r#"{"error":"invalid api key"}"#).gated(first_rx));
    harness
        .provider
        .push(gated_translate(TRANSLATE_HOLA, second_rx));
    let first = spawn_translate(Arc::clone(&harness.core), translate_input("first"));
    harness.provider.wait_for_requests(3).await;
    let second = spawn_translate(Arc::clone(&harness.core), translate_input("second"));
    harness.provider.wait_for_requests(4).await;
    first_tx.send(()).unwrap();
    second_tx.send(()).unwrap();
    assert!(first.await.unwrap().is_none());
    assert_eq!(second.await.unwrap().unwrap().translated_text, "Hola");
    assert_eq!(harness.provider.request_count(), 4);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_provider_switch_mid_flight_resolves_the_in_flight_translate_as_none() {
    let harness = provider_harness(vec![], both_providers).await;
    switch_libre_ok(&harness).await;
    let (release_tx, release_rx) = oneshot::channel();
    harness
        .provider
        .push(gated_translate(TRANSLATE_HOLA, release_rx));
    let in_flight = spawn_translate(Arc::clone(&harness.core), translate_input("stale"));
    harness.provider.wait_for_requests(3).await;
    let switched = switch_libre_ok(&harness).await;
    assert_eq!(switched.error, None);
    release_tx.send(()).unwrap();
    assert!(in_flight.await.unwrap().is_none());
    assert_eq!(harness.provider.request_count(), 5);
}

#[tokio::test(flavor = "multi_thread")]
async fn detects_are_not_sequenced_and_a_cancel_does_not_touch_them() {
    let harness = provider_harness(vec![], both_providers).await;
    switch_libre_ok(&harness).await;
    harness.provider.push(Reply::json(200, DETECT_ES));
    harness.provider.push(Reply::json(200, DETECT_ES));
    let core_a = Arc::clone(&harness.core);
    let core_b = Arc::clone(&harness.core);
    let first = tokio::spawn(async move { core_a.detect("uno".to_owned()).await });
    let second = tokio::spawn(async move { core_b.detect("dos".to_owned()).await });
    harness.core.translate_cancel();
    assert_eq!(first.await.unwrap().unwrap().detected_language, "es");
    assert_eq!(second.await.unwrap().unwrap().detected_language, "es");
}
