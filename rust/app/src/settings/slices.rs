use std::fmt;

use serde_json::{Map, Value};

use crate::settings::fields::{
    FieldError, OptionalField, any_string_field, bool_field, optional_any_string_field,
    optional_text, timeout_field, typed_field,
};
use crate::settings::url::{ENDPOINT_NON_EMPTY_MESSAGE, endpoint_url_value};
use crate::types::settings::{GoogleEdition, GoogleSettings, LibreSettings, ProvidersFile};

const SLICE_TAIL: &str = "slice must be an object";

fn redacted_key(key: Option<&OptionalField>) -> Option<&'static str> {
    key.as_ref()
        .and_then(|field| field.0.as_ref())
        .map(|_| "[redacted]")
}

#[derive(Debug)]
pub(crate) struct ProvidersPatch {
    google: Option<GooglePatch>,
    libretranslate: Option<LibrePatch>,
}

impl ProvidersPatch {
    pub(crate) fn parse(map: &Map<String, Value>) -> Result<Self, (&'static str, String)> {
        Ok(Self {
            google: parse_slice(map, "google", GooglePatch::parse)?,
            libretranslate: parse_slice(map, "libretranslate", LibrePatch::parse)?,
        })
    }

    pub(crate) fn merge_into(&self, providers: &mut ProvidersFile) {
        if let Some(google) = &self.google {
            google.merge_into(&mut providers.google);
        }
        if let Some(libretranslate) = &self.libretranslate {
            libretranslate.merge_into(&mut providers.libretranslate);
        }
    }
}

fn parse_slice<T, F>(
    map: &Map<String, Value>,
    provider_id: &'static str,
    parse: F,
) -> Result<Option<T>, (&'static str, String)>
where
    F: FnOnce(&Map<String, Value>) -> Result<T, String>,
{
    match map.get(provider_id) {
        None => Ok(None),
        Some(Value::Object(slice)) => parse(slice).map(Some).map_err(|tail| (provider_id, tail)),
        Some(_) => Err((provider_id, SLICE_TAIL.to_owned())),
    }
}

struct GooglePatch {
    enabled: Option<bool>,
    auth_mode: Option<crate::types::settings::GoogleAuthMode>,
    project_id: Option<String>,
    credentials_json_path: Option<String>,
    api_key: Option<OptionalField>,
    edition: Option<GoogleEdition>,
    location: Option<OptionalField>,
    request_timeout_ms: Option<u32>,
}

impl GooglePatch {
    fn parse(map: &Map<String, Value>) -> Result<Self, String> {
        Ok(Self {
            enabled: field(bool_field(map, "enabled"))?,
            auth_mode: field(typed_field(
                map,
                "authMode",
                "must be service-account or api-key",
            ))?,
            project_id: field(any_string_field(map, "projectId"))?,
            credentials_json_path: field(any_string_field(map, "credentialsJsonPath"))?,
            api_key: field(optional_text(map, "apiKey"))?,
            edition: field(typed_field(map, "edition", "must be basic or advanced"))?,
            location: field(optional_any_string_field(map, "location"))?,
            request_timeout_ms: field(timeout_field(map, "requestTimeoutMs"))?,
        })
    }

    fn merge_into(&self, google: &mut GoogleSettings) {
        if let Some(enabled) = self.enabled {
            google.enabled = enabled;
        }
        if let Some(auth_mode) = self.auth_mode {
            google.auth_mode = auth_mode;
        }
        if let Some(project_id) = &self.project_id {
            google.project_id.clone_from(project_id);
        }
        if let Some(path) = &self.credentials_json_path {
            google.credentials_json_path.clone_from(path);
        }
        if let Some(api_key) = &self.api_key {
            google.api_key.clone_from(&api_key.0);
        }
        if let Some(edition) = self.edition {
            google.edition = edition;
        }
        if let Some(location) = &self.location {
            google.location.clone_from(&location.0);
        }
        if let Some(timeout) = self.request_timeout_ms {
            google.request_timeout_ms = timeout;
        }
    }
}

impl fmt::Debug for GooglePatch {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("GooglePatch")
            .field("enabled", &self.enabled)
            .field("auth_mode", &self.auth_mode)
            .field("project_id", &self.project_id)
            .field("credentials_json_path", &self.credentials_json_path)
            .field("api_key", &redacted_key(self.api_key.as_ref()))
            .field("edition", &self.edition)
            .field("location", &self.location)
            .field("request_timeout_ms", &self.request_timeout_ms)
            .finish()
    }
}

struct LibrePatch {
    enabled: Option<bool>,
    endpoint: Option<String>,
    api_key: Option<OptionalField>,
    request_timeout_ms: Option<u32>,
    allow_self_signed_tls: Option<bool>,
}

impl LibrePatch {
    fn parse(map: &Map<String, Value>) -> Result<Self, String> {
        Ok(Self {
            enabled: field(bool_field(map, "enabled"))?,
            endpoint: endpoint_field(map)?,
            api_key: field(optional_text(map, "apiKey"))?,
            request_timeout_ms: field(timeout_field(map, "requestTimeoutMs"))?,
            allow_self_signed_tls: field(bool_field(map, "allowSelfSignedTls"))?,
        })
    }

    fn merge_into(&self, libre: &mut LibreSettings) {
        if let Some(enabled) = self.enabled {
            libre.enabled = enabled;
        }
        if let Some(endpoint) = &self.endpoint {
            libre.endpoint.clone_from(endpoint);
        }
        if let Some(api_key) = &self.api_key {
            libre.api_key.clone_from(&api_key.0);
        }
        if let Some(timeout) = self.request_timeout_ms {
            libre.request_timeout_ms = timeout;
        }
        if let Some(allow) = self.allow_self_signed_tls {
            libre.allow_self_signed_tls = allow;
        }
    }
}

impl fmt::Debug for LibrePatch {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("LibrePatch")
            .field("enabled", &self.enabled)
            .field("endpoint", &self.endpoint)
            .field("api_key", &redacted_key(self.api_key.as_ref()))
            .field("request_timeout_ms", &self.request_timeout_ms)
            .field("allow_self_signed_tls", &self.allow_self_signed_tls)
            .finish()
    }
}

fn endpoint_field(map: &Map<String, Value>) -> Result<Option<String>, String> {
    let Some(value) = map.get("endpoint") else {
        return Ok(None);
    };
    let Some(text) = value.as_str().filter(|text| !text.is_empty()) else {
        return Err(ENDPOINT_NON_EMPTY_MESSAGE.to_owned());
    };
    endpoint_url_value(text)
        .map(Some)
        .map_err(|err| err.message().to_owned())
}

fn field<T>(parsed: Result<Option<T>, FieldError>) -> Result<Option<T>, String> {
    parsed.map_err(|issue| format!("{} {}", issue.field, issue.tail))
}

#[cfg(test)]
mod tests {
    use super::ProvidersPatch;
    use crate::types::settings::{GoogleAuthMode, ProvidersFile};
    use serde_json::Value;

    fn parse_slice(slice: &str) -> Result<ProvidersPatch, (&'static str, String)> {
        let map: Value = serde_json::from_str(slice).expect("object");
        ProvidersPatch::parse(map.as_object().expect("map"))
    }

    fn merged(slice: &str) -> ProvidersFile {
        let patch = parse_slice(slice).expect("valid patch");
        let mut providers = ProvidersFile::default();
        patch.merge_into(&mut providers);
        providers
    }

    #[test]
    fn partial_slices_merge_field_by_field() {
        let providers =
            merged(r#"{"libretranslate":{"endpoint":" https://x.example ","enabled":true}}"#);
        assert_eq!(providers.libretranslate.endpoint, "https://x.example");
        assert!(providers.libretranslate.enabled);
        assert_eq!(providers.libretranslate.request_timeout_ms, 15_000);
        assert!(!providers.libretranslate.allow_self_signed_tls);
    }

    #[test]
    fn endpoint_rules_keep_their_own_messages() {
        let (_, tail) = parse_slice(r#"{"libretranslate":{"endpoint":"ftp://nope.example"}}"#)
            .expect_err("scheme");
        assert_eq!(tail, "endpoint must use http or https");
        let (_, tail) =
            parse_slice(r#"{"libretranslate":{"endpoint":"not a url"}}"#).expect_err("parse");
        assert_eq!(tail, "Invalid URL");
        let (provider_id, tail) =
            parse_slice(r#"{"libretranslate":{"endpoint":42}}"#).expect_err("type");
        assert_eq!(provider_id, "libretranslate");
        assert_eq!(tail, "endpoint must be a non-empty string");
        let (_, tail) = parse_slice(r#"{"libretranslate":{"endpoint":""}}"#).expect_err("empty");
        assert_eq!(tail, "endpoint must be a non-empty string");
    }

    #[test]
    fn slice_shape_and_fields_reject_with_plain_tails() {
        let (_, tail) = parse_slice(r#"{"google":null}"#).expect_err("null slice");
        assert_eq!(tail, "slice must be an object");
        let (_, tail) = parse_slice(r#"{"google":{"enabled":"yes"}}"#).expect_err("bool");
        assert_eq!(tail, "enabled must be true or false");
        let (_, tail) = parse_slice(r#"{"google":{"authMode":"oauth"}}"#).expect_err("enum");
        assert_eq!(tail, "authMode must be service-account or api-key");
        let (_, tail) = parse_slice(r#"{"google":{"edition":"pro"}}"#).expect_err("edition");
        assert_eq!(tail, "edition must be basic or advanced");
        let providers =
            merged(r#"{"google":{"authMode":"api-key","apiKey":"k","edition":"advanced"}}"#);
        assert_eq!(providers.google.auth_mode, GoogleAuthMode::ApiKey);
        assert_eq!(providers.google.api_key.as_deref(), Some("k"));
    }

    #[test]
    fn nullable_and_number_fields_follow_the_same_rules_as_the_app_patch() {
        let providers = merged(r#"{"google":{"apiKey":null,"location":null}}"#);
        assert!(providers.google.api_key.is_none());
        assert!(providers.google.location.is_none());
        let (_, tail) = parse_slice(r#"{"google":{"apiKey":""}}"#).expect_err("empty key");
        assert_eq!(tail, "apiKey must be a non-empty string or null");
        let (_, tail) =
            parse_slice(r#"{"libretranslate":{"requestTimeoutMs":-1}}"#).expect_err("timeout");
        assert_eq!(
            tail,
            "requestTimeoutMs must be a whole number of milliseconds greater than 0"
        );
    }

    #[test]
    fn patch_debug_never_shows_an_api_key() {
        let with_key = parse_slice(
            r#"{"google":{"apiKey":"zv-secret-value","enabled":true},"libretranslate":{"apiKey":"zv-secret-value"}}"#,
        )
        .expect("valid patch");
        let text = format!("{with_key:?}");
        assert!(!text.contains("zv-secret-value"), "{text}");
        assert!(text.contains("enabled: Some(true)"), "{text}");
        assert!(text.contains("\"[redacted]\""), "{text}");
        let without_key = parse_slice(r#"{"google":{"enabled":true}}"#).expect("valid patch");
        assert!(!format!("{without_key:?}").contains("[redacted]"));
    }
}
