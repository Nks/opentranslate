use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::Clock;
use crate::data_file::{ensure_private_dir, set_aside, write_private};
use crate::error::CoreError;
use crate::types::secrets::REDACTED;

pub(crate) const SECRETS_FILE: &str = "secrets.json";

const READ_FAILURE: &str = "The secrets file could not be read";
const WRITE_FAILURE: &str = "The secrets file could not be written";
const QUARANTINE_FAILURE: &str = "The damaged secrets file could not be set aside";

pub(crate) type MetadataEntries = BTreeMap<String, MetadataEntry>;

#[derive(Clone, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct MetadataEntry {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) cipher: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) last_updated: Option<String>,
}

impl fmt::Debug for MetadataEntry {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("MetadataEntry")
            .field("cipher", &self.cipher.as_ref().map(|_| REDACTED))
            .field("last_updated", &self.last_updated)
            .finish()
    }
}

pub(crate) struct MetadataFile {
    path: PathBuf,
    clock: Arc<dyn Clock>,
}

impl MetadataFile {
    pub(crate) fn new(data_dir: &Path, clock: Arc<dyn Clock>) -> Self {
        Self {
            path: data_dir.join(SECRETS_FILE),
            clock,
        }
    }

    pub(crate) fn load(&self) -> Result<MetadataEntries, CoreError> {
        let bytes = match fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(MetadataEntries::new()),
            Err(error) => return Err(cause_failure(READ_FAILURE, &error.to_string())),
        };
        if let Ok(entries) = serde_json::from_slice::<MetadataEntries>(&bytes) {
            return Ok(entries);
        }
        self.quarantine()?;
        Ok(MetadataEntries::new())
    }

    pub(crate) fn persist(&self, entries: &MetadataEntries) -> Result<(), CoreError> {
        let text = serde_json::to_string_pretty(entries)
            .map_err(|error| cause_failure(WRITE_FAILURE, &error.to_string()))?;
        if let Some(parent) = self.path.parent() {
            ensure_private_dir(parent)
                .map_err(|error| cause_failure(WRITE_FAILURE, &error.to_string()))?;
        }
        write_private(&self.path, text.as_bytes())
            .map_err(|error| cause_failure(WRITE_FAILURE, &error.to_string()))
    }

    fn quarantine(&self) -> Result<(), CoreError> {
        set_aside(&self.path, &self.clock.now_iso())
            .map_err(|error| cause_failure(QUARANTINE_FAILURE, &error.to_string()))?;
        Ok(())
    }
}

fn cause_failure(base: &str, cause: &str) -> CoreError {
    CoreError::InternalAppError {
        message: format!("{base}: {cause}"),
    }
}
