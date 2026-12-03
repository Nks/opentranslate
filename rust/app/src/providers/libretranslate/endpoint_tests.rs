use std::sync::Arc;

use serde_json::json;

use crate::core::{Core, CoreDeps};
use crate::deps::{Clock, IdSource, NoopCoreEvents, PathDataDir, TokioSleeper};
use crate::error::ErrorCategory;
use crate::http::server::fake_server;
use crate::secrets::SecretsVault;
use crate::settings::SettingsPlatform;
use crate::types::providers::ProviderSwitchRequest;

struct FixedClock;

impl Clock for FixedClock {
    fn now_ms(&self) -> i64 {
        1_700_000_000_000
    }

    fn now_iso(&self) -> String {
        "2023-11-14T22:13:20.000Z".to_owned()
    }
}

struct SeqIds;

impl IdSource for SeqIds {
    fn uuid_v4(&self) -> String {
        "00000001-0000-4000-8000-000000000000".to_owned()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn switching_to_a_saved_endpoint_outside_the_rule_sends_no_request() {
    let server = fake_server(vec![]).await;
    let dir = tempfile::tempdir().expect("temp dir");
    let clock: Arc<dyn Clock> = Arc::new(FixedClock);
    let vault = SecretsVault::in_memory(dir.path(), Arc::clone(&clock), None);
    let endpoint = format!("{}?mode=xml", server.base_url);
    std::fs::write(
        dir.path().join("settings.json"),
        json!({
            "schemaVersion": 1,
            "app": {
                "theme": "system",
                "debounceMs": 350,
                "historyEnabled": true
            },
            "providers": {
                "google": { "enabled": false },
                "libretranslate": {
                    "enabled": true,
                    "endpoint": endpoint,
                    "apiKey": null,
                    "requestTimeoutMs": 15000,
                    "allowSelfSignedTls": false
                }
            }
        })
        .to_string(),
    )
    .expect("seed settings");
    let core = Core::new(CoreDeps {
        clock,
        ids: Arc::new(SeqIds),
        data_dir: Arc::new(PathDataDir::new(dir.path())),
        vault,
        platform: SettingsPlatform::Linux,
        events: Arc::new(NoopCoreEvents),
        sleeper: Arc::new(TokioSleeper),
    })
    .expect("core");
    let request: ProviderSwitchRequest =
        serde_json::from_value(json!({ "providerId": "libretranslate" })).expect("request");
    let error = core.provider_switch(&request).await.unwrap_err();
    assert_eq!(error.category(), ErrorCategory::InternalAppError);
    assert_eq!(
        error.parts().app_text,
        "endpoint must not carry user info, query or fragment"
    );
    assert_eq!(
        server.request_count(),
        0,
        "the switch must refuse before any request"
    );
}
