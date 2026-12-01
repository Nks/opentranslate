use opentranslate_core::error::{CoreError, ErrorCategory};
use serde_json::json;

use crate::core_support::fake_provider::Reply;
use crate::core_support::{
    GOOGLE_LANGUAGES, both_providers, core_harness, provider_harness, switch_request,
};
use crate::support::{
    SETTINGS_DISABLED, SETTINGS_MIXED, SETTINGS_TXT, libre_documents_harness, message,
    queue_settings, rendered,
};

async fn status_wire(core: &opentranslate_core::core::Core) -> serde_json::Value {
    let status = core.document_status().await.expect("status");
    serde_json::to_value(status).expect("json")
}

#[tokio::test]
async fn status_without_adapter_reports_no_provider() {
    let harness = core_harness();
    let wire = status_wire(&harness.core).await;
    assert_eq!(
        wire,
        json!({ "supported": false, "formats": [], "message": "No provider selected" })
    );
}

#[tokio::test]
async fn status_reports_normalized_formats_as_available() {
    let harness = libre_documents_harness().await;
    queue_settings(&harness, SETTINGS_MIXED);
    let wire = status_wire(&harness.core).await;
    assert_eq!(
        wire,
        json!({
            "supported": true,
            "formats": [".txt", ".pdf"],
            "message": "Document translation available",
        })
    );
}

#[tokio::test]
async fn status_disabled_flag_and_404_report_unsupported() {
    let harness = libre_documents_harness().await;
    queue_settings(&harness, SETTINGS_DISABLED);
    assert_eq!(
        status_wire(&harness.core).await,
        json!({
            "supported": false,
            "formats": [],
            "message": "Document translation not supported by this provider",
        })
    );
    harness.provider.push(Reply::text(404, "gone"));
    assert_eq!(
        status_wire(&harness.core).await,
        json!({
            "supported": false,
            "formats": [],
            "message": "Document translation not supported by this provider",
        })
    );
}

#[tokio::test]
async fn status_rejects_endpoint_failure_instead_of_reporting_unsupported() {
    let harness = libre_documents_harness().await;
    harness.provider.push(Reply::text(503, "maintenance"));
    let failure = harness
        .core
        .document_status()
        .await
        .expect_err("503 rejects");
    assert_eq!(failure.category(), ErrorCategory::EndpointUnreachable);
    assert!(
        rendered(&failure).starts_with("[endpoint_unreachable] AppError: libretranslate: http 503"),
        "{}",
        rendered(&failure)
    );
    harness.provider.push(Reply::json(200, "42"));
    let shape_failure = harness
        .core
        .document_status()
        .await
        .expect_err("non-object body rejects");
    assert_eq!(
        shape_failure.category(),
        ErrorCategory::InvalidProviderResponse
    );
    assert!(
        message(&shape_failure)
            .contains("libretranslate: /frontend/settings response must be an object"),
        "{}",
        message(&shape_failure)
    );
}

#[tokio::test]
async fn status_probes_formats_on_every_call_and_changes_no_state() {
    let harness = libre_documents_harness().await;
    queue_settings(&harness, SETTINGS_TXT);
    queue_settings(&harness, SETTINGS_TXT);
    status_wire(&harness.core).await;
    status_wire(&harness.core).await;
    assert_eq!(
        harness.provider.paths(),
        [
            "/languages".to_owned(),
            "/frontend/settings".to_owned(),
            "/frontend/settings".to_owned(),
            "/frontend/settings".to_owned(),
        ]
    );
    let not_selected: CoreError = harness
        .core
        .document_translate(&crate::support::auto_request("/abs/notes.txt", "ru"))
        .await
        .expect_err("status selected nothing");
    assert_eq!(
        message(&not_selected),
        "document:translate: file was not selected through the document picker"
    );
}

#[tokio::test]
async fn google_status_reports_unsupported_without_any_request() {
    let harness = provider_harness(vec![], both_providers).await;
    harness.provider.push(Reply::json(200, GOOGLE_LANGUAGES));
    harness
        .core
        .provider_switch(&switch_request("google"))
        .await
        .expect("switch");
    let before = harness.provider.request_count();
    assert_eq!(
        status_wire(&harness.core).await,
        json!({
            "supported": false,
            "formats": [],
            "message": "Document translation not supported by this provider",
        })
    );
    assert_eq!(harness.provider.request_count(), before);
}
