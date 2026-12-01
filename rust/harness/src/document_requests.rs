use opentranslate_core::error::CoreError;
use opentranslate_core::types::documents::DocumentTranslateRequest;
use serde_json::Value;

use crate::lines::app_message_failure;

const INVALID_DROP_PAYLOAD: &str = "document:drop: invalid request payload";
const INVALID_TRANSLATE_PAYLOAD: &str = "document:translate: invalid request payload";

pub(crate) fn drop_file_path(args: Option<&Value>) -> Result<String, CoreError> {
    let single_key_path = args
        .and_then(Value::as_object)
        .filter(|payload| payload.len() == 1)
        .and_then(|payload| payload.get("filePath"))
        .and_then(Value::as_str);
    match single_key_path {
        Some(file_path) => Ok(file_path.to_owned()),
        None => Err(app_message_failure(INVALID_DROP_PAYLOAD)),
    }
}

pub(crate) fn translate_request(
    args: Option<&Value>,
) -> Result<DocumentTranslateRequest, CoreError> {
    let Some(value) = args.filter(|payload| payload.is_object()) else {
        return Err(app_message_failure(INVALID_TRANSLATE_PAYLOAD));
    };
    serde_json::from_value(value.clone())
        .map_err(|_| app_message_failure(INVALID_TRANSLATE_PAYLOAD))
}
