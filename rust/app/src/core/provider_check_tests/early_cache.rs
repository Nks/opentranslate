use std::sync::Arc;
use std::time::Duration;

use serde_json::json;

use crate::http::server_script::ScriptedResponse;
use crate::types::providers::ProviderSwitchRequest;

use super::{LIBRE_FRONTEND_SETTINGS, LIBRE_LANGUAGES, TwoProviders, wait_request_count};

#[tokio::test(flavor = "multi_thread")]
async fn a_switch_answers_language_list_from_the_cache_before_its_capabilities_request_returns() {
    let harness = TwoProviders::new().await;

    harness
        .libre
        .push_response(ScriptedResponse::status(200).json(LIBRE_LANGUAGES));
    harness.libre.push_response(
        ScriptedResponse::status(200)
            .json(LIBRE_FRONTEND_SETTINGS)
            .delay(Duration::from_millis(500)),
    );
    let switching_core = Arc::clone(&harness.core);
    let switching = tokio::spawn(async move {
        let request: ProviderSwitchRequest =
            serde_json::from_value(json!({ "providerId": "libretranslate" })).expect("request");
        switching_core.provider_switch(&request).await
    });
    wait_request_count(&harness.libre, 2).await;

    let cached = harness.cached_languages("libretranslate").await;
    assert_eq!(cached.len(), 2);
    assert_eq!(harness.libre.request_count(), 2);

    let switched = switching.await.expect("task").expect("switch");
    assert_eq!(switched.error, None);
    assert_eq!(switched.languages.len(), 2);
    assert_eq!(harness.libre.request_count(), 2);
}
