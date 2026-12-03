use std::collections::HashMap;

use crate::error::CoreError;
use crate::settings::fields::provider_slice_error;
use crate::settings::url::{ENDPOINT_NON_EMPTY_MESSAGE, endpoint_url_value};
use crate::types::providers::ProviderValue;
use crate::types::settings::{
    GoogleAuthMode, GoogleEdition, GoogleSettings, LibreSettings, ProviderSettingsPatch,
    ProvidersFile,
};

const BOOL_TAIL: &str = "must be true or false";
const STRING_TAIL: &str = "must be a string";
const SECRET_FIELD_KEY: &str = "apiKey";
const SECRET_FIELD_TAIL: &str = "must be saved through the key field, not settings";
const LOCATION_TAIL: &str = "must be a string or null";
const TIMEOUT_TAIL: &str = "must be a whole number of milliseconds greater than 0";
const AUTH_MODE_TAIL: &str = "must be service-account or api-key";
const EDITION_TAIL: &str = "must be basic or advanced";

type SliceIssue = String;

pub(crate) fn merge_providers(
    providers: &HashMap<String, ProviderSettingsPatch>,
    file: &mut ProvidersFile,
) -> Result<(), CoreError> {
    if let Some(patch) = providers.get("google") {
        merge_google(patch, &mut file.google)
            .map_err(|issue| provider_slice_error("google", &issue))?;
    }
    if let Some(patch) = providers.get("libretranslate") {
        merge_libretranslate(patch, &mut file.libretranslate)
            .map_err(|issue| provider_slice_error("libretranslate", &issue))?;
    }
    Ok(())
}

fn merge_google(
    patch: &ProviderSettingsPatch,
    google: &mut GoogleSettings,
) -> Result<(), SliceIssue> {
    let values = &patch.values;
    reject_secret_in_patch(values)?;
    if let Some(enabled) = boolean(values, "enabled")? {
        google.enabled = enabled;
    }
    if let Some(mode) = auth_mode(values)? {
        google.auth_mode = mode;
    }
    if let Some(project_id) = plain_string(values, "projectId")? {
        google.project_id = project_id;
    }
    if let Some(path) = plain_string(values, "credentialsJsonPath")? {
        google.credentials_json_path = path;
    }
    if let Some(edition) = edition(values)? {
        google.edition = edition;
    }
    nullable_any(values, "location", &mut google.location)?;
    if let Some(timeout) = timeout(values, "requestTimeoutMs")? {
        google.request_timeout_ms = timeout;
    }
    Ok(())
}

fn merge_libretranslate(
    patch: &ProviderSettingsPatch,
    libre: &mut LibreSettings,
) -> Result<(), SliceIssue> {
    let values = &patch.values;
    reject_secret_in_patch(values)?;
    if let Some(enabled) = boolean(values, "enabled")? {
        libre.enabled = enabled;
    }
    if let Some(endpoint) = endpoint(values)? {
        libre.endpoint = endpoint;
    }
    if let Some(timeout) = timeout(values, "requestTimeoutMs")? {
        libre.request_timeout_ms = timeout;
    }
    if let Some(allow) = boolean(values, "allowSelfSignedTls")? {
        libre.allow_self_signed_tls = allow;
    }
    Ok(())
}

fn boolean(values: &HashMap<String, ProviderValue>, key: &str) -> Result<Option<bool>, SliceIssue> {
    match values.get(key) {
        None => Ok(None),
        Some(ProviderValue::Boolean { value }) => Ok(Some(*value)),
        Some(_) => Err(format!("{key} {BOOL_TAIL}")),
    }
}

fn plain_string(
    values: &HashMap<String, ProviderValue>,
    key: &str,
) -> Result<Option<String>, SliceIssue> {
    match values.get(key) {
        None => Ok(None),
        Some(ProviderValue::Text { text }) => Ok(Some(text.clone())),
        Some(_) => Err(format!("{key} {STRING_TAIL}")),
    }
}

fn reject_secret_in_patch(values: &HashMap<String, ProviderValue>) -> Result<(), SliceIssue> {
    if values.contains_key(SECRET_FIELD_KEY) {
        return Err(format!("{SECRET_FIELD_KEY} {SECRET_FIELD_TAIL}"));
    }
    Ok(())
}

fn nullable_any(
    values: &HashMap<String, ProviderValue>,
    key: &'static str,
    target: &mut Option<String>,
) -> Result<(), SliceIssue> {
    match values.get(key) {
        None => Ok(()),
        Some(ProviderValue::Clear) => {
            target.take();
            Ok(())
        }
        Some(ProviderValue::Text { text }) => {
            *target = Some(text.clone());
            Ok(())
        }
        Some(_) => Err(format!("{key} {LOCATION_TAIL}")),
    }
}

fn timeout(values: &HashMap<String, ProviderValue>, key: &str) -> Result<Option<u32>, SliceIssue> {
    match values.get(key) {
        None => Ok(None),
        Some(ProviderValue::Number { value }) if *value > 0 => Ok(Some(*value)),
        Some(_) => Err(format!("{key} {TIMEOUT_TAIL}")),
    }
}

fn auth_mode(
    values: &HashMap<String, ProviderValue>,
) -> Result<Option<GoogleAuthMode>, SliceIssue> {
    match values.get("authMode") {
        None => Ok(None),
        Some(ProviderValue::Text { text }) => GoogleAuthMode::from_text(text)
            .map(Some)
            .ok_or_else(|| format!("authMode {AUTH_MODE_TAIL}")),
        Some(_) => Err(format!("authMode {AUTH_MODE_TAIL}")),
    }
}

fn edition(values: &HashMap<String, ProviderValue>) -> Result<Option<GoogleEdition>, SliceIssue> {
    match values.get("edition") {
        None => Ok(None),
        Some(ProviderValue::Text { text }) => GoogleEdition::from_text(text)
            .map(Some)
            .ok_or_else(|| format!("edition {EDITION_TAIL}")),
        Some(_) => Err(format!("edition {EDITION_TAIL}")),
    }
}

fn endpoint(values: &HashMap<String, ProviderValue>) -> Result<Option<String>, SliceIssue> {
    match values.get("endpoint") {
        None => Ok(None),
        Some(ProviderValue::Text { text }) if !text.is_empty() => endpoint_url_value(text)
            .map(Some)
            .map_err(|err| err.message().to_owned()),
        Some(_) => Err(ENDPOINT_NON_EMPTY_MESSAGE.to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::{merge_libretranslate, merge_providers};
    use crate::types::providers::ProviderValue;
    use crate::types::settings::{LibreSettings, ProviderSettingsPatch};
    use std::collections::HashMap;

    fn libre_patch(items: &[(&str, ProviderValue)]) -> ProviderSettingsPatch {
        ProviderSettingsPatch {
            values: items
                .iter()
                .map(|(key, value)| ((*key).to_owned(), value.clone()))
                .collect(),
        }
    }

    fn merged(items: &[(&str, ProviderValue)]) -> LibreSettings {
        let mut libre = LibreSettings::default();
        merge_libretranslate(&libre_patch(items), &mut libre).expect("valid patch");
        libre
    }

    fn tail(items: &[(&str, ProviderValue)]) -> String {
        let mut libre = LibreSettings::default();
        merge_libretranslate(&libre_patch(items), &mut libre).expect_err("patch must be rejected")
    }

    #[test]
    fn partial_slices_merge_field_by_field() {
        let libre = merged(&[
            ("endpoint", ProviderValue::text(" https://x.example ")),
            ("enabled", ProviderValue::from(true)),
        ]);
        assert_eq!(libre.endpoint, "https://x.example");
        assert!(libre.enabled);
        assert_eq!(libre.request_timeout_ms, 15_000);
        assert!(!libre.allow_self_signed_tls);
    }

    #[test]
    fn endpoint_rules_keep_their_own_messages() {
        assert_eq!(
            tail(&[("endpoint", ProviderValue::text("ftp://nope.example"))]),
            "endpoint must use http or https"
        );
        assert_eq!(
            tail(&[("endpoint", ProviderValue::text("not a url"))]),
            "Invalid URL"
        );
        assert_eq!(
            tail(&[("endpoint", ProviderValue::from(42_u32))]),
            "endpoint must be a non-empty string"
        );
        assert_eq!(
            tail(&[("endpoint", ProviderValue::text(""))]),
            "endpoint must be a non-empty string"
        );
    }

    #[test]
    fn a_patch_carrying_the_secret_field_is_rejected_toward_the_key_field() {
        for value in [ProviderValue::text("typed-value"), ProviderValue::Clear] {
            assert_eq!(
                tail(&[("apiKey", value.clone())]),
                "apiKey must be saved through the key field, not settings"
            );
        }
    }

    #[test]
    fn a_field_merging_the_secret_field_never_stores_it() {
        let mut google = crate::types::settings::GoogleSettings::default();
        let patch = crate::types::settings::ProviderSettingsPatch {
            values: HashMap::from([
                ("enabled".to_owned(), ProviderValue::from(true)),
                ("apiKey".to_owned(), ProviderValue::text("typed-value")),
            ]),
        };
        super::merge_google(&patch, &mut google).expect_err("secret field must be rejected");
        assert!(
            !google.enabled,
            "the patch must not merge any of its fields"
        );
    }

    #[test]
    fn number_fields_keep_their_own_messages() {
        assert_eq!(
            tail(&[("requestTimeoutMs", ProviderValue::from(0_u32))]),
            "requestTimeoutMs must be a whole number of milliseconds greater than 0"
        );
    }

    #[test]
    fn provider_slice_errors_name_their_provider() {
        let mut providers = HashMap::new();
        providers.insert(
            "libretranslate".to_owned(),
            libre_patch(&[("enabled", ProviderValue::text("yes"))]),
        );
        let mut file = crate::types::settings::ProvidersFile::default();
        let error = merge_providers(&providers, &mut file).expect_err("bool expected");
        assert_eq!(
            error.message(),
            "Invalid settings patch for provider \"libretranslate\": enabled must be true or false"
        );
    }
}
