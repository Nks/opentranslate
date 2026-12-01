use std::path::Path;

use opentranslate_core::error::{CoreError, ErrorParts};
use opentranslate_core::types::js_json::to_js_json;
use opentranslate_core::types::js_template_string;
use opentranslate_core::types::settings::CredentialProfile;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

pub(crate) const NOT_WIRED_MESSAGE: &str = "oracle: not wired yet";
pub(crate) const NO_PINNED_CLOCK_MESSAGE: &str = "oracle: no pinned clock";
pub(crate) const NO_PINNED_UUID_MESSAGE: &str = "oracle: no pinned uuid";
pub(crate) const VAULT_AFTER_BOOT_MESSAGE: &str = "oracle: vault_encrypt_available after boot";
pub(crate) const SEED_AFTER_BOOT_MESSAGE: &str = "oracle: seed after boot";
pub(crate) const INVALID_LINE_MESSAGE: &str = "oracle: invalid request line";
pub(crate) const FAKE_SERVER_MISSING_MESSAGE: &str = "oracle: fake provider script not found";
pub(crate) const FAKE_PORT_MESSAGE: &str = "oracle: fake provider did not report a port";
pub(crate) const FAKE_ROUTES_MESSAGE: &str = "oracle: fake routes rejected";
pub(crate) const FAKE_LOG_MESSAGE: &str = "oracle: fake provider log is unreadable";
pub(crate) const UNATTRIBUTED_HTTP_MESSAGE: &str = "oracle: unattributed http entry";
const VAULT_READ_FIELD: &str = "apiKey";
const PARITY_CALL_FIELD: &str = "call";

pub(crate) fn field<'a>(source: &'a Value, key: &str) -> Option<&'a Value> {
    match source {
        Value::Object(map) => map.get(key),
        _ => None,
    }
}

pub(crate) fn read_string(value: Option<&Value>) -> Option<&str> {
    value.and_then(Value::as_str)
}

pub(crate) fn read_number(value: Option<&Value>) -> Option<f64> {
    value
        .and_then(Value::as_f64)
        .filter(|number| number.is_finite())
}

pub(crate) fn read_boolean(value: Option<&Value>) -> Option<bool> {
    value.and_then(Value::as_bool)
}

pub(crate) fn normalized_id(value: Option<&Value>) -> Value {
    read_number(value).map_or(Value::Null, Value::from)
}

const NEGATIVE_ZERO_BITS: u64 = 0x8000_0000_0000_0000;

pub(crate) fn call_key(id: f64) -> u64 {
    match id.to_bits() {
        NEGATIVE_ZERO_BITS => 0,
        bits => bits,
    }
}

fn base_line(t: &str, id: Option<&Value>) -> Map<String, Value> {
    let mut line = Map::new();
    line.insert("t".to_owned(), Value::String(t.to_owned()));
    line.insert("id".to_owned(), id.cloned().unwrap_or(Value::Null));
    line
}

fn render_line(line: Map<String, Value>) -> String {
    to_js_json(&Value::Object(line))
}

pub(crate) fn result_line(id: Option<&Value>, result: &Value) -> String {
    let mut line = base_line("result", id);
    line.insert("result".to_owned(), result.clone());
    render_line(line)
}

pub(crate) fn error_line(id: Option<&Value>, error: &CoreError) -> String {
    let parts = error.parts();
    let mut line = base_line("error", id);
    line.insert(
        "category".to_owned(),
        Value::String(error.category_id().to_owned()),
    );
    line.insert(
        "name".to_owned(),
        Value::String(error.error_name().to_owned()),
    );
    line.insert("message".to_owned(), Value::String(parts.message.clone()));
    line.insert("app_text".to_owned(), Value::String(parts.app_text.clone()));
    line.insert(
        "detail".to_owned(),
        parts
            .detail
            .as_ref()
            .map_or(Value::Null, |text| Value::String(text.clone())),
    );
    line.insert("rendered".to_owned(), Value::String(error.rendered()));
    render_line(line)
}

pub(crate) fn plain_error(id: Option<&Value>, message: &str) -> String {
    let mut line = base_line("error", id);
    line.insert("category".to_owned(), Value::String("unknown".to_owned()));
    line.insert("name".to_owned(), Value::String("Error".to_owned()));
    line.insert("message".to_owned(), Value::String(message.to_owned()));
    line.insert("app_text".to_owned(), Value::String(message.to_owned()));
    line.insert("detail".to_owned(), Value::Null);
    line.insert(
        "rendered".to_owned(),
        Value::String(format!("[unknown] Error: {message}")),
    );
    render_line(line)
}

pub(crate) fn dump_line(id: Option<&Value>, what: &str, data: &Value) -> String {
    let mut line = base_line("dump", id);
    line.insert("what".to_owned(), Value::String(what.to_owned()));
    line.insert("data".to_owned(), data.clone());
    render_line(line)
}

pub(crate) fn vault_read_line(id: Option<&Value>, provider_id: &str) -> String {
    let mut line = base_line("vault_read", id);
    line.insert(
        "provider_id".to_owned(),
        Value::String(provider_id.to_owned()),
    );
    line.insert(
        "field".to_owned(),
        Value::String(VAULT_READ_FIELD.to_owned()),
    );
    render_line(line)
}

pub(crate) fn reveal_line(id: Option<&Value>, revealed: &str) -> String {
    let mut line = base_line("reveal", id);
    line.insert("path".to_owned(), Value::String(revealed.to_owned()));
    render_line(line)
}

pub(crate) fn documents_dump_line(id: Option<&Value>, documents: &[Value]) -> String {
    let mut line = base_line("dump", id);
    line.insert("documents".to_owned(), Value::Array(documents.to_vec()));
    render_line(line)
}

pub(crate) fn event_line(name: &str, text: &str) -> String {
    let mut line = Map::new();
    line.insert("t".to_owned(), Value::String("event".to_owned()));
    line.insert("name".to_owned(), Value::String(name.to_owned()));
    line.insert("text".to_owned(), Value::String(text.to_owned()));
    render_line(line)
}

pub(crate) fn settled_line(events: u64) -> String {
    let mut line = Map::new();
    line.insert("t".to_owned(), Value::String("settled".to_owned()));
    line.insert("events".to_owned(), Value::from(events));
    render_line(line)
}

const DATA_DIR_TOKEN: &str = "<data>";

pub(crate) fn expand_data_token(line: &str, data_root: &Path) -> String {
    if !line.contains(DATA_DIR_TOKEN) {
        return line.to_owned();
    }
    let quoted = to_js_json(&Value::String(data_root.to_string_lossy().into_owned()));
    let escaped = quoted
        .get(1..quoted.len().saturating_sub(1))
        .unwrap_or(quoted.as_str());
    line.replace(DATA_DIR_TOKEN, escaped)
}

pub(crate) fn app_message_failure(message: &str) -> CoreError {
    CoreError::InternalAppError(ErrorParts::app("AppError", message))
}

pub(crate) fn http_effect_line(fallback_id: Option<&Value>, entry: &Value) -> Option<String> {
    let entry = entry.as_object()?;
    let call = entry
        .get(PARITY_CALL_FIELD)
        .and_then(|value| read_number(Some(value)))
        .map(|_| entry[PARITY_CALL_FIELD].clone());
    let mut line = base_line("http", call.as_ref().or(fallback_id));
    for (name, value) in entry {
        if name != PARITY_CALL_FIELD {
            line.insert(name.clone(), value.clone());
        }
    }
    Some(render_line(line))
}

pub(crate) fn unattributed_http_text(entry: &Value) -> String {
    let method = read_string(field(entry, "method")).unwrap_or("");
    let path = read_string(field(entry, "path")).unwrap_or("");
    format!("{UNATTRIBUTED_HTTP_MESSAGE}: {method} {path}")
}

pub(crate) fn detect_text(args: Option<&Value>) -> String {
    js_template_string(args.and_then(|value| field(value, "text")))
}

pub(crate) fn parse_request<T>(args: Option<&Value>) -> Result<T, CoreError>
where
    T: DeserializeOwned,
{
    let payload = match args {
        Some(value) if value.is_object() => value.clone(),
        _ => Value::Object(Map::new()),
    };
    serde_json::from_value(payload).map_err(|error| serde_failure(&error))
}

pub(crate) fn json_of<T: serde::Serialize>(value: T) -> Result<Value, CoreError> {
    serde_json::to_value(value).map_err(|error| serde_failure(&error))
}

const VALIDATED_CREDENTIAL_PROFILE: &str = "google-service-account";

pub(crate) fn validated_profile(args: Option<&Value>) -> Option<CredentialProfile> {
    match args.and_then(|value| field(value, "validate")) {
        Some(Value::String(profile)) if profile == VALIDATED_CREDENTIAL_PROFILE => {
            Some(CredentialProfile::GoogleServiceAccount)
        }
        _ => None,
    }
}

pub(crate) fn join_lines(lines: &[String]) -> String {
    lines.join("\n")
}

pub(crate) fn serde_failure(error: &serde_json::Error) -> CoreError {
    let message = error.to_string();
    CoreError::Unknown(ErrorParts::with_detail("Error", &message, "", &message))
}

pub(crate) fn library_failure(name: &str, message: &str) -> CoreError {
    CoreError::Unknown(ErrorParts::with_detail(name, message, "", message))
}
