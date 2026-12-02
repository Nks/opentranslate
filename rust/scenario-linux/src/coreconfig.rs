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

const SETTINGS_FILE_NAME: &str = "settings.json";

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
    // The runner never touches secrets, so it must not probe or wake the host keystore.
    let vault = SecretsVault::in_memory(&data_dir, Arc::clone(&clock), None);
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

pub fn saved_setting(xdg_config_home: &Path, key: &str) -> Result<String, String> {
    let file = app_data_dir(xdg_config_home).join(SETTINGS_FILE_NAME);
    let text = std::fs::read_to_string(&file).map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            format!("no settings file at {}", file.display())
        } else {
            format!("settings file read failed at {}: {error}", file.display())
        }
    })?;
    let parsed: serde_json::Value = serde_json::from_str(&text).map_err(|error| {
        format!(
            "settings file at {} is not valid JSON: {error}",
            file.display()
        )
    })?;
    let mut current = &parsed;
    for segment in key.split('.') {
        let Some(next) = current.get(segment) else {
            return Err(format!("runner settings have no string value at {key}"));
        };
        current = next;
    }
    current
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| format!("runner settings have no string value at {key}"))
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
    fn saved_setting_reads_a_persisted_string_by_dotted_key() {
        let xdg = scratch_xdg("saved");
        apply_settings_patch(
            &xdg,
            &object(&json!({
                "providers": {
                    "libretranslate": { "enabled": true, "endpoint": "http://127.0.0.1:9" }
                }
            })),
        )
        .expect("configure");
        assert_eq!(
            super::saved_setting(&xdg, "providers.libretranslate.endpoint").expect("endpoint"),
            "http://127.0.0.1:9"
        );
        let missing = super::saved_setting(&xdg, "providers.libretranslate.apiKey")
            .expect_err("missing key must error");
        assert!(missing.contains("no string value at"), "{missing}");
        let not_a_string = super::saved_setting(&xdg, "providers.libretranslate.enabled")
            .expect_err("boolean is not a string");
        assert!(
            not_a_string.contains("no string value at"),
            "{not_a_string}"
        );
        std::fs::remove_dir_all(&xdg).expect("cleanup");
    }

    #[test]
    fn saved_setting_reads_the_settings_file_without_touching_the_directory() {
        let xdg = scratch_xdg("readonly");
        let app_dir = app_data_dir(&xdg);
        std::fs::create_dir_all(&app_dir).expect("app dir");
        std::fs::write(
            app_dir.join(super::SETTINGS_FILE_NAME),
            r#"{"providers":{"libretranslate":{"endpoint":"http://127.0.0.1:9"}}}"#,
        )
        .expect("settings file");
        let before = directory_snapshot(&xdg);
        assert_eq!(
            super::saved_setting(&xdg, "providers.libretranslate.endpoint").expect("endpoint"),
            "http://127.0.0.1:9"
        );
        assert_eq!(directory_snapshot(&xdg), before);
        assert!(!app_dir.join("history.db").exists());
        assert!(!app_dir.join("history.db-wal").exists());
        std::fs::remove_dir_all(&xdg).expect("cleanup");
    }

    #[test]
    fn saved_setting_reports_a_missing_file_and_creates_nothing() {
        let xdg = scratch_xdg("missingfile");
        let error = super::saved_setting(&xdg, "providers.libretranslate.endpoint")
            .expect_err("missing file must error");
        assert!(error.contains("no settings file at"), "{error}");
        assert!(
            !app_data_dir(&xdg).exists(),
            "the read must not create the app dir"
        );
        assert_eq!(directory_snapshot(&xdg), Vec::new());
        std::fs::remove_dir_all(&xdg).expect("cleanup");
    }

    fn directory_snapshot(dir: &std::path::Path) -> Vec<(std::path::PathBuf, Vec<u8>)> {
        let mut entries: Vec<(std::path::PathBuf, Vec<u8>)> = Vec::new();
        let mut stack = vec![dir.to_path_buf()];
        while let Some(current) = stack.pop() {
            let Ok(read) = std::fs::read_dir(&current) else {
                continue;
            };
            for item in read.flatten() {
                let path = item.path();
                if path.is_dir() {
                    entries.push((path.clone(), Vec::new()));
                    stack.push(path);
                } else {
                    entries.push((path.clone(), std::fs::read(&path).expect("entry bytes")));
                }
            }
        }
        entries.sort();
        entries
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
