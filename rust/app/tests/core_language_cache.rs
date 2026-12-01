mod core_support;

use core_support::fake_provider::Reply;
use core_support::{
    both_providers, language_request, provider_harness, switch_google_api_key_ok, switch_libre_ok,
    switch_request,
};
use serde_json::json;

#[tokio::test]
async fn language_list_serves_the_cache_without_http() {
    let harness = provider_harness(vec![], both_providers).await;
    switch_libre_ok(&harness).await;
    let cached = harness
        .core
        .language_list(&language_request("libretranslate"))
        .await
        .unwrap();
    assert_eq!(cached.len(), 2);
    assert_eq!(harness.provider.request_count(), 2);
}

#[tokio::test]
async fn an_empty_catalog_refetches_on_every_language_list_call() {
    let harness = provider_harness(vec![], both_providers).await;
    harness.provider.push(Reply::json(200, r"[]"));
    harness
        .provider
        .push(Reply::json(200, r#"{"filesTranslation":false}"#));
    harness
        .core
        .provider_switch(&switch_request("libretranslate"))
        .await
        .unwrap();
    assert_eq!(harness.provider.request_count(), 2);
    harness.provider.push(Reply::json(200, r"[]"));
    assert!(
        harness
            .core
            .language_list(&language_request("libretranslate"))
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(harness.provider.request_count(), 3);
    harness.provider.push(Reply::json(200, r"[]"));
    assert!(
        harness
            .core
            .language_list(&language_request("libretranslate"))
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(harness.provider.request_count(), 4);
}

#[tokio::test]
async fn language_list_answers_empty_for_cached_absent_and_other_providers() {
    let harness = provider_harness(vec![], both_providers).await;
    switch_google_api_key_ok(&harness).await;
    assert!(
        harness
            .core
            .language_list(&language_request("libretranslate"))
            .await
            .unwrap()
            .is_empty()
    );
    assert!(
        harness
            .core
            .language_list(&language_request("deepl"))
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(harness.provider.request_count(), 1);
}

#[tokio::test]
async fn a_failed_switch_activates_the_adapter_and_keeps_the_language_cache() {
    let harness = provider_harness(vec![], both_providers).await;
    switch_libre_ok(&harness).await;
    let closed = core_support::settings_providers_patch(json!({
        "libretranslate": core_support::libre_slice("http://127.0.0.1:9"),
    }));
    harness.core.settings_update(&closed).unwrap();
    let response = harness
        .core
        .provider_switch(&switch_request("libretranslate"))
        .await
        .unwrap();
    assert!(response.languages.is_empty());
    assert!(!response.capabilities.text_translation);
    let error = response.error.unwrap();
    assert!(
        error.starts_with("libretranslate: network error \u{2014} "),
        "raw message: {error}"
    );
    let cached = harness
        .core
        .language_list(&language_request("libretranslate"))
        .await
        .unwrap();
    assert_eq!(cached.len(), 2);
    assert_eq!(harness.provider.request_count(), 2);
}
