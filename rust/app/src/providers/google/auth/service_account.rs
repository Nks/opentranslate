use serde::Deserialize;
use serde_json::Value;
use serde_json::error::Category;
use serde_json::from_value;

pub(crate) struct ServiceAccount {
    pub(crate) client_email: String,
    pub(crate) private_key: String,
}

pub(crate) const MISSING_CLIENT_EMAIL: &str = "service account file is missing client_email";
pub(crate) const MISSING_PRIVATE_KEY: &str = "service account file is missing private_key";
pub(crate) const NOT_A_SERVICE_ACCOUNT_OBJECT: &str =
    "service account file is not a JSON object with client_email and private_key";
pub(crate) const NOT_VALID_JSON: &str = "service account file is not valid JSON";

#[derive(Deserialize)]
struct ServiceAccountJson {
    #[serde(default)]
    client_email: Option<String>,
    #[serde(default)]
    private_key: Option<String>,
}

impl ServiceAccount {
    pub(crate) fn load(path: &str) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|err| format!("{err}: {path}"))?;
        let root: Value = serde_json::from_str(&text).map_err(|err| json_root_error(&err))?;
        let parsed: ServiceAccountJson = object_fields(root)?;
        Ok(Self {
            client_email: usable_text(parsed.client_email)
                .ok_or_else(|| MISSING_CLIENT_EMAIL.to_owned())?,
            private_key: usable_text(parsed.private_key)
                .ok_or_else(|| MISSING_PRIVATE_KEY.to_owned())?,
        })
    }
}

fn json_root_error(err: &serde_json::Error) -> String {
    match err.classify() {
        Category::Syntax | Category::Eof => format!("{NOT_VALID_JSON}: {err}"),
        Category::Data | Category::Io => NOT_A_SERVICE_ACCOUNT_OBJECT.to_owned(),
    }
}

fn object_fields(root: Value) -> Result<ServiceAccountJson, String> {
    if !root.is_object() {
        return Err(NOT_A_SERVICE_ACCOUNT_OBJECT.to_owned());
    }
    from_value(root).map_err(|_| NOT_A_SERVICE_ACCOUNT_OBJECT.to_owned())
}

fn usable_text(text: Option<String>) -> Option<String> {
    text.filter(|value| !value.is_empty())
}
