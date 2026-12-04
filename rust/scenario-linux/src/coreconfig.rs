use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use opentranslate_core::deps::{PathDataDir, TokioSleeper};
use opentranslate_core::history::iso_utc;
use opentranslate_core::settings::SettingsPlatform;
use opentranslate_core::types::settings::SettingsPatch;
use opentranslate_core::{Clock, Core, CoreDeps, IdSource, NoopCoreEvents, SecretsVault};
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
    let vault = runner_vault_never_touching_keystore(&data_dir, &clock);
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

fn runner_vault_never_touching_keystore(data_dir: &Path, clock: &Arc<dyn Clock>) -> SecretsVault {
    SecretsVault::in_memory(data_dir, Arc::clone(clock), None)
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

pub fn ensure_app_dir(xdg_config_home: &Path) -> Result<(), String> {
    std::fs::create_dir_all(app_data_dir(xdg_config_home))
        .map_err(|error| format!("runner app data dir: {error}"))?;
    Ok(())
}

#[must_use]
pub fn endpoint_patch(origin: &str) -> Map<String, serde_json::Value> {
    serde_json::from_value(serde_json::json!({
        "providers": { "libretranslate": { "endpoint": origin } }
    }))
    .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::{app_data_dir, apply_settings_patch, build_core, ensure_app_dir};
    use crate::rundir::create_private_dir;
    use serde_json::{Map, json};
    use std::path::PathBuf;

    fn scratch_xdg(label: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let xdg = std::env::temp_dir().join(format!(
            "translator-rn-scenlinux6-coreconfig-{label}-{}-{nanos}",
            std::process::id()
        ));
        create_private_dir(&xdg).expect("private scratch dir");
        xdg
    }

    fn object(value: &serde_json::Value) -> Map<String, serde_json::Value> {
        value.as_object().cloned().expect("object")
    }

    #[test]
    fn ensure_app_dir_creates_the_core_data_directory() {
        let xdg = scratch_xdg("ensure");
        ensure_app_dir(&xdg).expect("app dir");
        assert!(app_data_dir(&xdg).is_dir());
        std::fs::remove_dir_all(&xdg).expect("cleanup");
    }

    #[test]
    fn a_later_patch_keeps_the_active_provider_selection_and_other_keys() {
        let xdg = scratch_xdg("merge");
        apply_settings_patch(
            &xdg,
            &object(&json!({
                "app": {
                    "theme": "dark",
                    "activeProvider": {
                        "providerId": "libretranslate",
                        "sourceSelection": { "mode": "explicit", "code": "en" },
                        "targetLanguage": "ru"
                    }
                }
            })),
        )
        .expect("configure");
        apply_settings_patch(&xdg, &object(&json!({ "app": { "debounceMs": 500 } })))
            .expect("second patch");
        let snapshot = build_core(&xdg)
            .expect("core")
            .settings_get()
            .expect("settings");
        assert_eq!(
            snapshot.app.active_provider.provider_id.as_deref(),
            Some("libretranslate")
        );
        assert_eq!(
            serde_json::to_value(&snapshot.app.active_provider.source_selection)
                .expect("selection")
                .to_string(),
            json!({ "mode": "explicit", "code": "en" }).to_string()
        );
        assert_eq!(
            snapshot.app.active_provider.target_language.as_deref(),
            Some("ru")
        );
        assert_eq!(
            serde_json::to_value(snapshot.app.theme).expect("theme"),
            json!("dark")
        );
        std::fs::remove_dir_all(&xdg).expect("cleanup");
    }
}
