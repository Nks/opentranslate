mod core_support;

use std::sync::Arc;

use core_support::fake_provider::Reply;
use core_support::{
    FixedClock, GOOGLE_LANGUAGES, START_MS, SeqIds, TOKEN_OK, TempDir,
    google_service_account_slice, provider_harness, service_account_file, switch_request,
};
use opentranslate_core::core::{Core, CoreDeps};
use opentranslate_core::deps::{NoopCoreEvents, PathDataDir};
use opentranslate_core::secrets::SecretsVault;
use opentranslate_core::settings::SettingsPlatform;
use serde_json::json;

#[test]
fn core_deps_has_no_endpoint_override_field() {
    let dir = TempDir::new();
    let clock = Arc::new(FixedClock::new(START_MS));
    let core = Core::new(CoreDeps {
        clock: clock.clone(),
        ids: Arc::new(SeqIds::default()),
        data_dir: Arc::new(PathDataDir::new(dir.path())),
        vault: SecretsVault::in_memory(dir.path(), clock, None),
        platform: SettingsPlatform::Linux,
        events: Arc::new(NoopCoreEvents),
        sleeper: Arc::new(core_support::NoopSleeper),
    })
    .unwrap();
    let descriptors = core.providers_list();
    let ids: Vec<&str> = descriptors
        .iter()
        .map(|descriptor| descriptor.id.as_str())
        .collect();
    assert_eq!(ids, ["google", "libretranslate"]);
}

#[tokio::test]
async fn parity_endpoints_reach_the_google_token_and_base_urls() {
    let account = service_account_file();
    let harness = provider_harness(vec![], |origin| {
        json!({
            "google": google_service_account_slice(&account.credentials_path),
            "libretranslate": core_support::libre_slice(origin),
        })
    })
    .await;
    harness.provider.push(Reply::json(200, TOKEN_OK));
    harness.provider.push(Reply::json(200, GOOGLE_LANGUAGES));
    let response = harness
        .core
        .provider_switch(&switch_request("google"))
        .await
        .unwrap();
    assert_eq!(response.error, None);
    assert_eq!(harness.provider.paths(), ["/token", "/languages?target=en"]);
}
