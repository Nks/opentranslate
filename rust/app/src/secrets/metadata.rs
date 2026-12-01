use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{Map, Value};

use crate::Clock;
use crate::error::{CoreError, ErrorParts};
use crate::types::js_json::to_js_json_indented;
use crate::types::js_template_string;

pub(crate) const SECRETS_FILE: &str = "secrets.json";

const METADATA_INDENT: usize = 2;

pub(crate) struct MetadataFile {
    path: PathBuf,
    clock: Arc<dyn Clock>,
}

/// A parsed `secrets.json` keeping today's raw-parse shape: property access
/// on a non-object document behaves like JavaScript's, throwing the same
/// `TypeError` texts instead of silently starting over from an empty map.
#[derive(Debug)]
pub(crate) enum MetadataDocument {
    Entries(Map<String, Value>),
    NonObject(Value),
}

impl MetadataDocument {
    /// Reads one provider's entry, like `file[providerId]`: a null document
    /// throws where any other non-object document answers no such entry.
    pub(crate) fn read_property(&self, provider_id: &str) -> Result<Option<&Value>, CoreError> {
        match self {
            Self::Entries(entries) => Ok(entries.get(provider_id)),
            Self::NonObject(Value::Null) => Err(property_failure(&format!(
                "Cannot read properties of null (reading '{provider_id}')"
            ))),
            Self::NonObject(_) => Ok(None),
        }
    }

    /// Assigns one provider's entry, like `file[providerId] = entry`: every
    /// non-object document throws, the array one because `JSON.stringify`
    /// would silently drop the named property (fixed per ADR-016).
    pub(crate) fn write_property(
        &self,
        provider_id: &str,
        entry: Value,
    ) -> Result<Map<String, Value>, CoreError> {
        match self {
            Self::Entries(entries) => {
                let mut updated = entries.clone();
                updated.insert(provider_id.to_owned(), entry);
                Ok(updated)
            }
            Self::NonObject(shape) => {
                Err(property_failure(&write_failure_message(provider_id, shape)))
            }
        }
    }

    /// Removes one provider's entry, like `delete file[providerId]`: a null
    /// document throws and `None` answers a non-object document whose named
    /// property never existed to remove.
    pub(crate) fn remove_property(
        &self,
        provider_id: &str,
    ) -> Result<Option<Map<String, Value>>, CoreError> {
        match self {
            Self::Entries(entries) => {
                let mut updated = entries.clone();
                updated.remove(provider_id);
                Ok(Some(updated))
            }
            Self::NonObject(Value::Null) => Err(property_failure(
                "Cannot convert undefined or null to object",
            )),
            Self::NonObject(_) => Ok(None),
        }
    }
}

impl MetadataFile {
    pub(crate) fn new(data_dir: &Path, clock: Arc<dyn Clock>) -> Self {
        Self {
            path: data_dir.join(SECRETS_FILE),
            clock,
        }
    }

    /// Reads the metadata file; a file that is not valid JSON is quarantined
    /// under a stamped name and the read continues from empty metadata,
    /// because the file holds only `lastUpdated` values while the keys live
    /// in the OS keystore.
    pub(crate) fn load(&self) -> Result<MetadataDocument, CoreError> {
        match fs::read_to_string(&self.path) {
            Err(error) if error.kind() == ErrorKind::NotFound => {
                Ok(MetadataDocument::Entries(Map::new()))
            }
            Err(error) => Err(library_failure("Error", &error.to_string())),
            Ok(text) => match serde_json::from_str::<Value>(&text) {
                Ok(Value::Object(entries)) => Ok(MetadataDocument::Entries(entries)),
                Ok(other) => Ok(MetadataDocument::NonObject(other)),
                Err(_) => {
                    self.quarantine()?;
                    Ok(MetadataDocument::Entries(Map::new()))
                }
            },
        }
    }

    pub(crate) fn persist(&self, entries: &Map<String, Value>) -> Result<(), CoreError> {
        let text = to_js_json_indented(&Value::Object(entries.clone()), METADATA_INDENT);
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| library_failure("Error", &error.to_string()))?;
        }
        let temp_path = temp_path(&self.path);
        fs::write(&temp_path, text.as_bytes())
            .map_err(|error| library_failure("Error", &error.to_string()))?;
        fs::rename(&temp_path, &self.path)
            .map_err(|error| library_failure("Error", &error.to_string()))
    }

    fn quarantine(&self) -> Result<(), CoreError> {
        let stamp = corruption_stamp(&self.clock.now_iso());
        let target = quarantined_path(&self.path, &stamp);
        fs::rename(&self.path, &target)
            .map_err(|error| library_failure("Error", &error.to_string()))
    }
}

fn corruption_stamp(now_iso: &str) -> String {
    now_iso
        .chars()
        .map(|ch| if ch == ':' || ch == '.' { '-' } else { ch })
        .collect()
}

fn quarantined_path(target: &Path, stamp: &str) -> PathBuf {
    let mut candidate = corrupted_name(target, stamp);
    let mut repeat = 1;
    while candidate.exists() {
        candidate = corrupted_name(target, &format!("{stamp}-{repeat}"));
        repeat += 1;
    }
    candidate
}

fn corrupted_name(target: &Path, stamp: &str) -> PathBuf {
    let mut name = target.as_os_str().to_os_string();
    name.push(format!(".corrupted-{stamp}"));
    PathBuf::from(name)
}

fn temp_path(target: &Path) -> PathBuf {
    let mut temp = target.as_os_str().to_os_string();
    temp.push(".tmp");
    PathBuf::from(temp)
}

fn library_failure(name: &str, message: &str) -> CoreError {
    CoreError::Unknown(ErrorParts::with_detail(name, message, "", message))
}

fn property_failure(message: &str) -> CoreError {
    CoreError::Unknown(ErrorParts::with_detail("TypeError", message, "", message))
}

fn write_failure_message(provider_id: &str, shape: &Value) -> String {
    if let Value::Null = shape {
        return format!("Cannot set properties of null (setting '{provider_id}')");
    }
    format!(
        "Cannot create property '{provider_id}' on {} '{}'",
        shape_kind(shape),
        js_template_string(Some(shape))
    )
}

fn shape_kind(shape: &Value) -> &'static str {
    match shape {
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) | Value::Null => "object",
    }
}
