mod core_support;

use std::sync::Arc;

use core_support::{FixedClock, START_MS, SeqIds, TempDir};
use opentranslate_core::core::{Core, CoreDeps};
use opentranslate_core::deps::{NoopCoreEvents, PathDataDir};
use opentranslate_core::secrets::SecretsVault;
use opentranslate_core::settings::SettingsPlatform;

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
