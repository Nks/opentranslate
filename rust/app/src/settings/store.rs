use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde_json::{Map, Value};

use crate::error::{CoreError, ErrorParts};
use crate::settings::defaults::{SETTINGS_FILE_NAME, default_settings_file, schema_version_value};
use crate::settings::deps::{Clock, DataDir};
use crate::settings::merge::{app_update_error, fs_error, merge_settings_file};
use crate::settings::schema::validate_app_value;
use crate::settings::schema::validate_settings_file;
use crate::settings::slices;
use crate::types::js_json::{to_js_json, to_js_json_indented};
use crate::types::settings::{SettingsPatch, SettingsSnapshot};

const WRITE_INDENT: usize = 2;
const QUARANTINE_SEPARATOR_REPLACEMENTS: [char; 2] = [':', '.'];
const ROOT_ENTRY: &str = "";

pub struct SettingsStore {
    data_dir: Box<dyn DataDir>,
    clock: Box<dyn Clock>,
    state: Mutex<Value>,
}

impl SettingsStore {
    #[must_use]
    pub fn new(data_dir: Box<dyn DataDir>, clock: Box<dyn Clock>) -> Self {
        Self {
            data_dir,
            clock,
            state: Mutex::new(default_settings_file()),
        }
    }

    /// Reproduces the `settings:get` handler: `load()` plus its response shape.
    ///
    /// # Errors
    ///
    /// Never errors: every read, parse, or validation failure falls back to
    /// defaults, matching the shipped store.
    pub fn settings_get(&self) -> Result<SettingsSnapshot, CoreError> {
        let mut state = self.lock_state();
        self.load_locked(&mut state);
        snapshot_of(&state)
    }

    /// Reproduces the `settings:update` handler: merge, validate, atomic write.
    ///
    /// # Errors
    ///
    /// `CoreError::Unknown` with the shipped text when a provider patch slice
    /// is invalid (`Invalid settings patch for provider`), when the merged app
    /// fails validation (`Invalid settings update at app.`), or when creating
    /// the directory or writing the file fails.
    pub fn settings_update(&self, patch: &SettingsPatch) -> Result<SettingsSnapshot, CoreError> {
        let mut state = self.lock_state();
        let merged = merge_settings_file(&state, patch.app.as_ref(), patch.providers.as_ref())?;
        validate_merged_app(&merged)?;
        self.write_settings_file(&merged)?;
        *state = merged;
        snapshot_of(&state)
    }

    /// Reproduces the `settings:reset` handler: defaults become current, then rewrite.
    ///
    /// # Errors
    ///
    /// `CoreError::Unknown` carrying the raw failure when creating the
    /// directory or writing the file fails.
    pub fn settings_reset(&self) -> Result<SettingsSnapshot, CoreError> {
        let mut state = self.lock_state();
        let defaults = default_settings_file();
        *state = defaults.clone();
        self.write_settings_file(&defaults)?;
        snapshot_of(&defaults)
    }

    fn lock_state(&self) -> MutexGuard<'_, Value> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn load_locked(&self, state: &mut Value) {
        let target = self.data_dir.resolve(SETTINGS_FILE_NAME);
        let raw = match fs::read(&target) {
            Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
            Err(err) if err.kind() == ErrorKind::NotFound => {
                *state = default_settings_file();
                return;
            }
            Err(_) => {
                *state = default_settings_file();
                return;
            }
        };
        let Ok(parsed) = serde_json::from_str::<Value>(&raw) else {
            self.quarantine(&target);
            *state = default_settings_file();
            return;
        };
        let migrated = migrate(&parsed);
        let mut issues = Vec::new();
        let Some(file) = validate_settings_file(&migrated, &mut issues) else {
            self.quarantine(&target);
            *state = default_settings_file();
            return;
        };
        let mut current = Map::new();
        current.insert("schemaVersion".to_owned(), schema_version_value());
        current.insert("app".to_owned(), file.app);
        current.insert(
            "providers".to_owned(),
            Value::Object(validated_loaded_providers(&file.providers)),
        );
        *state = Value::Object(current);
    }

    fn quarantine(&self, target: &std::path::Path) {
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
        let mut renamed = target.as_os_str().to_os_string();
        renamed.push(format!(".corrupted-{stamp}"));
        let _ = fs::rename(target, PathBuf::from(renamed));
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

fn validate_merged_app(merged: &Value) -> Result<(), CoreError> {
    let mut issues = Vec::new();
    validate_app_value(merged.get("app").unwrap_or(&Value::Null), &[], &mut issues);
    if issues.is_empty() {
        return Ok(());
    }
    Err(app_update_error(&issues))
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

fn migrate(raw: &Value) -> Value {
    match raw {
        Value::Object(map) => {
            let mut next = map.clone();
            if !next.contains_key("schemaVersion") {
                next.insert("schemaVersion".to_owned(), schema_version_value());
            }
            if let Some(app @ Value::Object(_)) = next.get("app").cloned() {
                next.insert("app".to_owned(), migrate_app(&app));
            }
            Value::Object(next)
        }
        Value::Array(items) => {
            let mut next: Map<String, Value> = Map::new();
            for (index, item) in items.iter().enumerate() {
                next.insert(index.to_string(), item.clone());
            }
            next.insert("schemaVersion".to_owned(), schema_version_value());
            Value::Object(next)
        }
        other => other.clone(),
    }
}

fn migrate_app(app: &Value) -> Value {
    let Value::Object(map) = app else {
        return app.clone();
    };
    let mut next = map.clone();
    if let Some(Value::String(raw)) = next.get("activeProvider") {
        let structured = serde_json::json!({
            "providerId": raw,
            "sourceSelection": { "mode": "auto" },
            "targetLanguage": null
        });
        next.insert("activeProvider".to_owned(), structured);
    }
    if !next.contains_key("showTray") {
        next.insert("showTray".to_owned(), serde_json::json!(true));
    }
    if !next.contains_key("closeBehavior") {
        next.insert("closeBehavior".to_owned(), serde_json::json!("ask"));
    }
    if !next.contains_key("targetHistory") {
        next.insert("targetHistory".to_owned(), serde_json::json!([]));
    }
    Value::Object(next)
}

#[cfg(test)]
mod tests {
    use super::migrate;
    use crate::settings::defaults::CURRENT_SCHEMA_VERSION;
    use serde_json::{Value, json};

    #[test]
    fn migrate_injects_schema_version_and_backfills_app_defaults() {
        let migrated = migrate(&json!({
            "app": {"launchAtStartup": false, "activeProvider": "google"}
        }));
        assert_eq!(migrated["schemaVersion"], json!(1));
        assert_eq!(
            migrated["app"]["activeProvider"]["providerId"],
            json!("google")
        );
        assert_eq!(
            migrated["app"]["activeProvider"]["sourceSelection"],
            json!({"mode": "auto"})
        );
        assert_eq!(
            migrated["app"]["activeProvider"]["targetLanguage"],
            json!(null)
        );
        assert_eq!(migrated["app"]["showTray"], json!(true));
        assert_eq!(migrated["app"]["closeBehavior"], json!("ask"));
        assert_eq!(migrated["app"]["targetHistory"], json!([]));
    }

    #[test]
    fn migrate_is_conservative_about_primitives_and_partial_objects() {
        let null_version = migrate(&json!({"schemaVersion": null, "app": {}}));
        assert!(null_version["schemaVersion"].is_null());
        for primitive in [json!(null), json!(5), json!("x"), json!(true)] {
            assert_eq!(migrate(&primitive), primitive);
        }
        let partial = migrate(&json!({"app": {"activeProvider": {"providerId": "google"}}}));
        assert_eq!(
            partial["app"]["activeProvider"],
            json!({"providerId": "google"})
        );
    }

    #[test]
    fn migrate_turns_arrays_into_indexed_objects() {
        let migrated = migrate(&json!(["a", "b"]));
        let Value::Object(map) = &migrated else {
            panic!("object expected");
        };
        assert_eq!(map["0"], json!("a"));
        assert_eq!(map["1"], json!("b"));
        assert_eq!(map["schemaVersion"], json!(CURRENT_SCHEMA_VERSION));
    }
}
