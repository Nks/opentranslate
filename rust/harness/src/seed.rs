use opentranslate_core::error::CoreError;
use serde_json::Value;

use crate::dumps::{SECRETS_FILE_NAME, SETTINGS_FILE_NAME};
use crate::lines::{
    INVALID_LINE_MESSAGE, SEED_AFTER_BOOT_MESSAGE, error_line, library_failure, plain_error,
    read_string,
};
use crate::session::Session;

const SEEDABLE_NAMES: [&str; 2] = [SETTINGS_FILE_NAME, SECRETS_FILE_NAME];

impl Session {
    pub(crate) fn handle_seed(
        &self,
        id: Option<&Value>,
        name: Option<&Value>,
        text: Option<&Value>,
    ) -> Option<String> {
        if self.core.is_some() {
            return Some(plain_error(id, SEED_AFTER_BOOT_MESSAGE));
        }
        let Some(name) = read_string(name) else {
            return Some(plain_error(id, INVALID_LINE_MESSAGE));
        };
        let Some(text) = read_string(text) else {
            return Some(plain_error(id, INVALID_LINE_MESSAGE));
        };
        if !SEEDABLE_NAMES.contains(&name) {
            return Some(plain_error(id, INVALID_LINE_MESSAGE));
        }
        let target = self.data_root().join(name);
        match std::fs::write(target, text) {
            Ok(()) => None,
            Err(error) => Some(error_line(id, &write_failure(&error))),
        }
    }
}

fn write_failure(error: &std::io::Error) -> CoreError {
    library_failure("Error", &error.to_string())
}
