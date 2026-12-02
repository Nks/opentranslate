use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use opentranslate_core::deps::{PathDataDir, TokioSleeper};
use opentranslate_core::history::iso_utc;
use opentranslate_core::settings::SettingsPlatform;
use opentranslate_core::types::settings::SettingsPatch;
use opentranslate_core::{
    Clock, Core, CoreDeps, IdSource, NoopCoreEvents, SecretStore, SecretsVault,
};
use serde_json::Map;

pub const APP_DATA_DIR_NAME: &str = "opentranslate-desktop";

#[must_use]
pub fn app_data_dir(xdg_config_home: &Path) -> PathBuf {
    xdg_config_home.join(APP_DATA_DIR_NAME)
}

pub struct RunnerClock;

impl Clock for RunnerClock {
    fn now_ms(&self) -> i64 {
        let elapsed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
    }

    fn now_iso(&self) -> String {
        iso_utc(self.now_ms())
    }
}

#[derive(Default)]
pub struct RunnerIds {
    counter: AtomicU64,
}

impl IdSource for RunnerIds {
    fn uuid_v4(&self) -> String {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let counter = self.counter.fetch_add(1, Ordering::SeqCst);
        let first = u64::try_from(nanos).unwrap_or(u64::MAX) ^ (counter << 32);
        format!("runner-{first:016x}-{counter:016x}")
    }
}

fn build_core(xdg_config_home: &Path) -> Result<Core, String> {
    let data_dir = app_data_dir(xdg_config_home);
    std::fs::create_dir_all(&data_dir).map_err(|error| format!("runner core data dir: {error}"))?;
    let clock: Arc<dyn Clock> = Arc::new(RunnerClock);
    let keyring_vault = SecretsVault::keyring(&data_dir, Arc::clone(&clock), None);
    let vault = if keyring_vault.is_available() {
        keyring_vault
    } else {
        SecretsVault::ephemeral(&data_dir, Arc::clone(&clock), None)
    };
    Core::new(CoreDeps {
        clock,
        ids: Arc::new(RunnerIds::default()),
        data_dir: Arc::new(PathDataDir::new(&data_dir)),
        vault,
        platform: SettingsPlatform::Linux,
        events: Arc::new(NoopCoreEvents),
        sleeper: Arc::new(TokioSleeper),
    })
    .map_err(|error| format!("runner core build: {}", error.category_id()))
}

pub fn apply_settings_patch(
    xdg_config_home: &Path,
    patch: &Map<String, serde_json::Value>,
) -> Result<(), String> {
    let core = build_core(xdg_config_home)?;
    let parsed: SettingsPatch = serde_json::from_value(serde_json::Value::Object(patch.clone()))
        .map_err(|error| format!("runner settings patch rejected: {error}"))?;
    core.settings_update(&parsed)
        .map_err(|error| format!("runner settings_update failed: {}", error.category_id()))?;
    Ok(())
}

#[must_use]
pub fn endpoint_patch(origin: &str) -> Map<String, serde_json::Value> {
    serde_json::from_value(serde_json::json!({
        "providers": { "libretranslate": { "endpoint": origin } }
    }))
    .unwrap_or_default()
}
