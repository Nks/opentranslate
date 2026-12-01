use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use crate::error::{CoreError, ErrorParts};
use crate::types::js_json::to_js_json_indented;
use crate::types::js_template_string;

pub(crate) const SECRETS_FILE: &str = "secrets.json";

const METADATA_INDENT: usize = 2;

pub(crate) struct MetadataFile {
    path: PathBuf,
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
    pub(crate) fn new(data_dir: &Path) -> Self {
        Self {
            path: data_dir.join(SECRETS_FILE),
        }
    }

    pub(crate) fn load(&self) -> Result<MetadataDocument, CoreError> {
        match fs::read_to_string(&self.path) {
            Err(error) if error.kind() == ErrorKind::NotFound => {
                Ok(MetadataDocument::Entries(Map::new()))
            }
            Err(error) => Err(library_failure("Error", &error.to_string())),
            Ok(text) => match serde_json::from_str::<Value>(&text) {
                Ok(Value::Object(entries)) => Ok(MetadataDocument::Entries(entries)),
                Ok(other) => Ok(MetadataDocument::NonObject(other)),
                Err(error) => Err(library_failure("SyntaxError", &error.to_string())),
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

#[cfg(test)]
mod tests {
    use super::{MetadataDocument, MetadataFile};
    use serde_json::{Map, Value, json};
    use std::path::PathBuf;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "translator-rn-secrets-metadata-ut-{}-{}",
            name,
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn entries(pairs: &[(&str, Value)]) -> Map<String, Value> {
        let mut map = Map::new();
        for (key, value) in pairs {
            map.insert((*key).to_owned(), value.clone());
        }
        map
    }

    #[test]
    fn missing_file_reads_empty_and_creates_nothing() {
        let dir = scratch("missing");
        let file = MetadataFile::new(&dir);
        assert!(matches!(
            file.load().unwrap(),
            MetadataDocument::Entries(map) if map.is_empty()
        ));
        assert!(!dir.exists());
    }

    #[test]
    fn corrupt_file_reads_as_a_syntax_error_and_writes_nothing() {
        let dir = scratch("corrupt");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("secrets.json"), "{x").unwrap();
        let file = MetadataFile::new(&dir);
        let error = file.load().unwrap_err();
        assert_eq!(error.category_id(), "unknown");
        assert_eq!(error.error_name(), "SyntaxError");
        assert_eq!(error.parts().app_text, "");
        assert!(error.parts().detail.is_some());
        assert_eq!(
            std::fs::read_to_string(dir.join("secrets.json")).unwrap(),
            "{x"
        );
        let written = entries(&[("google", json!({"lastUpdated": "t"}))]);
        file.persist(&written).unwrap();
        let reloaded = file.load().unwrap();
        match reloaded {
            MetadataDocument::Entries(loaded) => assert_eq!(loaded, written),
            MetadataDocument::NonObject(_) => panic!("reloaded document lost its entries"),
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn non_object_documents_keep_their_shape() {
        let dir = scratch("non-object");
        std::fs::create_dir_all(&dir).unwrap();
        for text in ["null", "5", "\"hi\"", "[1,2]", "true"] {
            std::fs::write(dir.join("secrets.json"), text).unwrap();
            let file = MetadataFile::new(&dir);
            let expected: Value = serde_json::from_str(text).unwrap();
            match file.load().unwrap() {
                MetadataDocument::NonObject(shape) => {
                    assert_eq!(shape, expected, "case: {text}");
                }
                MetadataDocument::Entries(_) => panic!("document lost its shape: {text}"),
            }
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn persist_writes_stringify_indent_two_bytes_without_trailing_newline() {
        let dir = scratch("bytes");
        let file = MetadataFile::new(&dir);
        let written = entries(&[
            (
                "google",
                json!({"cipher": "blob", "lastUpdated": "2023-11-14T22:13:20.000Z"}),
            ),
            (
                "libretranslate",
                json!({"lastUpdated": "2023-11-14T22:13:21.000Z"}),
            ),
        ]);
        file.persist(&written).unwrap();
        let raw = std::fs::read_to_string(dir.join("secrets.json")).unwrap();
        let expected = "{\n  \"google\": {\n    \"cipher\": \"blob\",\n    \"lastUpdated\": \"2023-11-14T22:13:20.000Z\"\n  },\n  \"libretranslate\": {\n    \"lastUpdated\": \"2023-11-14T22:13:21.000Z\"\n  }\n}";
        assert_eq!(raw, expected);
        assert!(!dir.join("secrets.json.tmp").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn persist_creates_missing_parent_directories() {
        let base = scratch("nested");
        let dir = base.join("deeper");
        let file = MetadataFile::new(&dir);
        file.persist(&Map::new()).unwrap();
        assert!(dir.join("secrets.json").exists());
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn unreadable_file_reports_an_error_named_failure() {
        let dir = scratch("unreadable");
        std::fs::create_dir_all(dir.join("secrets.json")).unwrap();
        let file = MetadataFile::new(&dir);
        let error = file.load().unwrap_err();
        assert_eq!(error.category_id(), "unknown");
        assert_eq!(error.error_name(), "Error");
        assert_eq!(error.parts().app_text, "");
        assert!(error.parts().detail.is_some());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
