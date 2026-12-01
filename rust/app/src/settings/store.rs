use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde_json::{Map, Value};

use crate::error::{CoreError, ErrorParts};
use crate::settings::accelerator::SettingsPlatform;
use crate::settings::defaults::{SETTINGS_FILE_NAME, default_settings_file, schema_version_value};
use crate::settings::deps::{Clock, DataDir};
use crate::settings::merge::{app_update_error, fs_error, merge_settings_file};
use crate::settings::migrate::migrate;
use crate::settings::patch_gate::check_patch_shape;
use crate::settings::schema::{validate_app_value, validate_settings_file};
use crate::settings::slices;
use crate::settings::write_block::{
    SettingsWriteBlock, SettingsWriteReason, block_error, newer_version_block, unreadable_block,
};
use crate::settings::zod::number_value;
use crate::types::js_json::{to_js_json, to_js_json_indented};
use crate::types::settings::{SettingsPatch, SettingsSnapshot};

const WRITE_INDENT: usize = 2;
const QUARANTINE_SEPARATOR_REPLACEMENTS: [char; 2] = [':', '.'];
const ROOT_ENTRY: &str = "";
const CORRUPTED_BASE: &str = ".corrupted-";

struct StoreState {
    file: Value,
    block: Option<SettingsWriteBlock>,
}

pub struct SettingsStore {
    data_dir: Box<dyn DataDir>,
    clock: Box<dyn Clock>,
    platform: SettingsPlatform,
    state: Mutex<StoreState>,
}

impl SettingsStore {
    #[must_use]
    pub fn new(
        data_dir: Box<dyn DataDir>,
        clock: Box<dyn Clock>,
        platform: SettingsPlatform,
    ) -> Self {
        Self {
            data_dir,
            clock,
            platform,
            state: Mutex::new(StoreState {
                file: default_settings_file(),
                block: None,
            }),
        }
    }

    /// Reproduces the `settings:get` handler: `load()` plus its response shape.
    ///
    /// # Errors
    ///
    /// Never errors: every read, parse, or validation failure falls back to
    /// defaults for this run. A read failure other than a missing file, or a
    /// `schemaVersion` above the current one, also puts the store in read-only
    /// mode, reported by `settings_write_block`.
    pub fn settings_get(&self) -> Result<SettingsSnapshot, CoreError> {
        let mut state = self.lock_state();
        self.load_locked(&mut state);
        snapshot_of(&state.file)
    }

    /// Current read-only reason for the UIs to display; `None` while the store
    /// can write.
    #[must_use]
    pub fn settings_write_block(&self) -> Option<SettingsWriteBlock> {
        self.lock_state().block.clone()
    }

    /// Reproduces the `settings:update` handler: patch shape, merge, validate, atomic write.
    ///
    /// # Errors
    ///
    /// `CoreError::Unknown` with the shipped text when a present patch value
    /// is not an object (`Invalid settings update at app|providers.`), when a
    /// provider patch slice is invalid (`Invalid settings patch for provider`),
    /// when the merged app fails validation (`Invalid settings update at
    /// app.`), or when creating the directory or writing the file fails.
    /// `CoreError::InternalAppError` when the store is read-only; a read that
    /// fails is retried once before that error.
    pub fn settings_update(&self, patch: &SettingsPatch) -> Result<SettingsSnapshot, CoreError> {
        let mut state = self.lock_state();
        self.ensure_writable_locked(&mut state)?;
        check_patch_shape(patch)?;
        let merged =
            merge_settings_file(&state.file, patch.app.as_ref(), patch.providers.as_ref())?;
        self.validate_merged_app(&merged)?;
        self.write_settings_file(&merged)?;
        state.file = merged;
        snapshot_of(&state.file)
    }

    /// Reproduces the `settings:reset` handler: defaults become current, then rewrite.
    ///
    /// # Errors
    ///
    /// `CoreError::Unknown` carrying the raw failure when creating the
    /// directory or writing the file fails. `CoreError::InternalAppError` when
    /// the store is read-only; a read that fails is retried once before that
    /// error.
    pub fn settings_reset(&self) -> Result<SettingsSnapshot, CoreError> {
        let mut state = self.lock_state();
        self.ensure_writable_locked(&mut state)?;
        let defaults = default_settings_file();
        state.file = defaults.clone();
        self.write_settings_file(&defaults)?;
        snapshot_of(&defaults)
    }

    fn ensure_writable_locked(&self, state: &mut StoreState) -> Result<(), CoreError> {
        let Some(block) = state.block.clone() else {
            return Ok(());
        };
        if block.reason != SettingsWriteReason::Unreadable {
            return Err(block_error(&block));
        }
        self.load_locked(state);
        if let Some(retried) = &state.block {
            return Err(block_error(retried));
        }
        Ok(())
    }

    fn lock_state(&self) -> MutexGuard<'_, StoreState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn load_locked(&self, state: &mut StoreState) {
        let target = self.data_dir.resolve(SETTINGS_FILE_NAME);
        let raw = match fs::read(&target) {
            Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
            Err(err) if err.kind() == ErrorKind::NotFound => {
                state.file = default_settings_file();
                state.block = None;
                return;
            }
            Err(err) => {
                state.file = default_settings_file();
                state.block = Some(unreadable_block(&target, &err));
                return;
            }
        };
        let Ok(parsed) = serde_json::from_str::<Value>(&raw) else {
            self.quarantine(&target);
            state.file = default_settings_file();
            state.block = None;
            return;
        };
        let migrated = migrate(&parsed);
        let mut issues = Vec::new();
        let Some(file) = validate_settings_file(&migrated, &mut issues, self.platform) else {
            self.quarantine(&target);
            state.file = default_settings_file();
            state.block = None;
            return;
        };
        let mut current = Map::new();
        current.insert("schemaVersion".to_owned(), schema_version_value());
        current.insert("app".to_owned(), file.app);
        current.insert(
            "providers".to_owned(),
            Value::Object(validated_loaded_providers(&file.providers)),
        );
        state.file = Value::Object(current);
        state.block = newer_version_state(&parsed, &target);
    }

    fn quarantine(&self, target: &Path) {
        let stamp = self
            .clock
            .now_iso()
            .chars()
            .map(|ch| {
                if QUARANTINE_SEPARATOR_REPLACEMENTS.contains(&ch) {
                    '-'
                } else {
                    ch
                }
            })
            .collect::<String>();
        let mut attempt = 0_u64;
        let candidate = loop {
            let mut renamed = target.as_os_str().to_os_string();
            if attempt == 0 {
                renamed.push(format!("{CORRUPTED_BASE}{stamp}"));
            } else {
                renamed.push(format!("{CORRUPTED_BASE}{stamp}-{attempt}"));
            }
            let renamed = PathBuf::from(renamed);
            if renamed.symlink_metadata().is_err() {
                break renamed;
            }
            attempt += 1;
        };
        let _ = fs::rename(target, candidate);
    }

    fn write_settings_file(&self, file: &Value) -> Result<(), CoreError> {
        let dir = self.data_dir.resolve(ROOT_ENTRY);
        fs::create_dir_all(&dir).map_err(|err| fs_error(&err))?;
        let target = self.data_dir.resolve(SETTINGS_FILE_NAME);
        let mut tmp = target.as_os_str().to_os_string();
        tmp.push(".tmp");
        let data = to_js_json_indented(file, WRITE_INDENT);
        fs::write(&tmp, data.as_bytes()).map_err(|err| fs_error(&err))?;
        fs::rename(&tmp, &target).map_err(|err| fs_error(&err))?;
        Ok(())
    }

    fn validate_merged_app(&self, merged: &Value) -> Result<(), CoreError> {
        let mut issues = Vec::new();
        validate_app_value(
            merged.get("app").unwrap_or(&Value::Null),
            &[],
            &mut issues,
            self.platform,
        );
        if issues.is_empty() {
            return Ok(());
        }
        Err(app_update_error(&issues))
    }
}

fn newer_version_state(parsed: &Value, target: &Path) -> Option<SettingsWriteBlock> {
    let version = parsed.get("schemaVersion").and_then(number_value)?;
    (version > 1.0).then(|| newer_version_block(target, version))
}

fn validated_loaded_providers(providers: &Map<String, Value>) -> Map<String, Value> {
    let mut validated = Map::new();
    for descriptor in slices::registry() {
        let basis = match providers.get(descriptor.id) {
            Some(value) if !value.is_null() => value.clone(),
            _ => (descriptor.defaults)(),
        };
        let mut issues = Vec::new();
        let slice = match (descriptor.validate)(&basis, &mut issues) {
            Some(parsed) => parsed,
            None => (descriptor.defaults)(),
        };
        validated.insert(descriptor.id.to_owned(), slice);
    }
    validated
}

fn snapshot_of(file: &Value) -> Result<SettingsSnapshot, CoreError> {
    let payload = Value::Object({
        let mut map = Map::new();
        map.insert(
            "app".to_owned(),
            file.get("app").cloned().unwrap_or(Value::Null),
        );
        map.insert(
            "providers".to_owned(),
            file.get("providers").cloned().unwrap_or(Value::Null),
        );
        map
    });
    let normalized = serde_json::from_str::<Value>(&to_js_json(&payload)).unwrap_or(payload);
    serde_json::from_value(normalized).map_err(|err| {
        let message = err.to_string();
        CoreError::Unknown(ErrorParts::with_detail("Error", &message, "", &message))
    })
}
