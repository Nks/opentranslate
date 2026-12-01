use serde_json::Value;

use super::is_truthy_js;

pub(crate) struct ServiceAccount {
    pub(crate) client_email: String,
    pub(crate) private_key: String,
}

pub(crate) const MISSING_CLIENT_EMAIL: &str =
    "The incoming JSON object does not contain a client_email field";
pub(crate) const MISSING_PRIVATE_KEY: &str =
    "The incoming JSON object does not contain a private_key field";
pub(crate) const NOT_A_CREDENTIAL_OBJECT: &str =
    "Must pass in a JSON object containing the service account auth settings.";

impl ServiceAccount {
    pub(crate) fn load(path: &str) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|err| format!("{err}: {path}"))?;
        let parsed: Value = serde_json::from_str(&text).map_err(|err| err.to_string())?;
        Self::from_value(&parsed)
    }

    fn from_value(parsed: &Value) -> Result<Self, String> {
        match parsed {
            Value::Object(map) => {
                let client_email = required_text(map.get("client_email"))
                    .ok_or_else(|| MISSING_CLIENT_EMAIL.to_owned())?;
                let private_key = required_text(map.get("private_key"))
                    .ok_or_else(|| MISSING_PRIVATE_KEY.to_owned())?;
                Ok(Self {
                    client_email,
                    private_key,
                })
            }
            other if !is_truthy_js(other) => Err(NOT_A_CREDENTIAL_OBJECT.to_owned()),
            _ => Err(MISSING_CLIENT_EMAIL.to_owned()),
        }
    }
}

fn required_text(value: Option<&Value>) -> Option<String> {
    value
        .and_then(Value::as_str)
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}
