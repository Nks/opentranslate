use std::io;
use std::path::Path;

use serde_json::{Map, Value};

use crate::data_file::write_private;

const PROVIDERS_SECTION: &str = "providers";
const LEGACY_API_KEY_FIELD: &str = "apiKey";

pub(crate) fn strip_legacy_api_keys(root: &mut Map<String, Value>) -> bool {
    let Some(Value::Object(providers)) = root.get_mut(PROVIDERS_SECTION) else {
        return false;
    };
    let mut stripped = false;
    for slice in providers.values_mut() {
        if let Value::Object(fields) = slice {
            stripped |= fields.remove(LEGACY_API_KEY_FIELD).is_some();
        }
    }
    stripped
}

pub(crate) fn write_without_legacy_api_keys(
    target: &Path,
    root: &Map<String, Value>,
) -> io::Result<()> {
    match serde_json::to_vec_pretty(root) {
        Ok(data) => write_private(target, &data),
        Err(err) => Err(io::Error::other(err.to_string())),
    }
}
