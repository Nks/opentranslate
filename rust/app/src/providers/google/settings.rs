use std::fmt;
use std::time::Duration;

use serde_json::Value;

use crate::error::{CoreError, ErrorCategory};
use crate::http::app_message_error;

const REDACTED: &str = "<redacted>";

pub(crate) enum GoogleAuthMode {
    ApiKey { inline_key: String },
    ServiceAccount { credentials_json_path: String },
}

pub(crate) struct GoogleProviderSettings {
    pub(crate) auth_mode: GoogleAuthMode,
    pub(crate) request_timeout: Duration,
}

impl fmt::Debug for GoogleAuthMode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ApiKey { .. } => formatter
                .debug_struct("ApiKey")
                .field("inline_key", &REDACTED)
                .finish(),
            Self::ServiceAccount {
                credentials_json_path,
            } => formatter
                .debug_struct("ServiceAccount")
                .field("credentials_json_path", credentials_json_path)
                .finish(),
        }
    }
}

impl fmt::Debug for GoogleProviderSettings {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("GoogleProviderSettings")
            .field("auth_mode", &self.auth_mode)
            .field("request_timeout", &self.request_timeout)
            .finish()
    }
}

impl GoogleProviderSettings {
    pub(crate) fn from_value(settings: &Value) -> Result<Self, CoreError> {
        let auth_mode = match settings.get("authMode").and_then(Value::as_str) {
            Some("api-key") => GoogleAuthMode::ApiKey {
                inline_key: inline_api_key(settings)?,
            },
            Some("service-account") => GoogleAuthMode::ServiceAccount {
                credentials_json_path: settings
                    .get("credentialsJsonPath")
                    .and_then(Value::as_str)
                    .ok_or_else(unvalidated_settings)?
                    .to_owned(),
            },
            Some(_) | None => return Err(unvalidated_settings()),
        };
        let request_timeout_ms = settings
            .get("requestTimeoutMs")
            .and_then(Value::as_u64)
            .ok_or_else(unvalidated_settings)?;
        Ok(Self {
            auth_mode,
            request_timeout: Duration::from_millis(request_timeout_ms),
        })
    }
}

fn inline_api_key(settings: &Value) -> Result<String, CoreError> {
    match settings.get("apiKey") {
        None | Some(Value::Null) => Ok(String::new()),
        Some(Value::String(key)) => Ok(key.clone()),
        Some(_) => Err(unvalidated_settings()),
    }
}

fn unvalidated_settings() -> CoreError {
    app_message_error(
        ErrorCategory::InternalAppError,
        "google: adapter built without a validated provider settings slice",
    )
}

#[cfg(test)]
mod tests {
    use super::{GoogleAuthMode, GoogleProviderSettings};
    use crate::error::ErrorCategory;
    use serde_json::{Value, json};
    use std::time::Duration;

    fn api_key_slice(api_key: &Value) -> Value {
        json!({
            "enabled": true,
            "authMode": "api-key",
            "projectId": "demo",
            "credentialsJsonPath": "",
            "apiKey": api_key,
            "edition": "basic",
            "location": null,
            "requestTimeoutMs": 15000,
        })
    }

    fn inline_of(settings: &Value) -> String {
        match GoogleProviderSettings::from_value(settings)
            .expect("validated slice")
            .auth_mode
        {
            GoogleAuthMode::ApiKey { inline_key } => inline_key,
            GoogleAuthMode::ServiceAccount { .. } => panic!("wrong auth mode"),
        }
    }

    #[test]
    fn reads_the_validated_api_key_slice() {
        let slice = api_key_slice(&json!("inline-k"));
        let settings = GoogleProviderSettings::from_value(&slice).unwrap();
        assert_eq!(inline_of(&slice), "inline-k");
        assert_eq!(settings.request_timeout, Duration::from_secs(15));
    }

    #[test]
    fn absent_or_null_api_key_is_the_empty_inline_key() {
        assert_eq!(inline_of(&api_key_slice(&Value::Null)), "");
        assert_eq!(inline_of(&api_key_slice(&json!(""))), "");
        let without_key = json!({
            "enabled": true,
            "authMode": "api-key",
            "projectId": "demo",
            "requestTimeoutMs": 15000,
        });
        assert_eq!(inline_of(&without_key), "");
    }

    #[test]
    fn reads_the_validated_service_account_slice() {
        let settings = GoogleProviderSettings::from_value(&json!({
            "enabled": true,
            "authMode": "service-account",
            "projectId": "demo",
            "credentialsJsonPath": "/keys/sa.json",
            "apiKey": null,
            "edition": "basic",
            "location": null,
            "requestTimeoutMs": 15000,
        }))
        .unwrap();
        match settings.auth_mode {
            GoogleAuthMode::ServiceAccount {
                ref credentials_json_path,
            } => assert_eq!(credentials_json_path, "/keys/sa.json"),
            GoogleAuthMode::ApiKey { .. } => panic!("wrong auth mode"),
        }
    }

    #[test]
    fn debug_output_never_prints_the_inline_key() {
        let sentinel = "SENTINEL-INLINE-KEY-9e2c";
        let settings =
            GoogleProviderSettings::from_value(&api_key_slice(&json!(sentinel))).unwrap();
        let settings_text = format!("{settings:?}");
        let mode_text = format!("{:?}", settings.auth_mode);
        for text in [&settings_text, &mode_text] {
            assert!(!text.contains(sentinel), "{text:?} leaks the inline key");
            assert!(text.contains("<redacted>"), "{text:?} omits the redaction");
        }
    }

    #[test]
    fn malformed_slices_are_refused_honestly() {
        for slice in [
            json!(null),
            json!(5),
            json!({}),
            json!({"authMode": "api-key", "apiKey": "k"}),
            json!({"requestTimeoutMs": 15000}),
        ] {
            let error = GoogleProviderSettings::from_value(&slice).unwrap_err();
            assert_eq!(error.category(), ErrorCategory::InternalAppError);
            assert_eq!(error.error_name(), "AppError");
            assert_eq!(
                error.parts().message,
                "google: adapter built without a validated provider settings slice"
            );
        }
    }

    #[test]
    fn malformed_auth_modes_are_refused() {
        for auth_mode in [json!("apikey"), json!(5), Value::Null, json!("")] {
            let mut slice = api_key_slice(&json!("k"));
            slice["authMode"] = auth_mode.clone();
            assert!(
                GoogleProviderSettings::from_value(&slice).is_err(),
                "case: {auth_mode}"
            );
        }
    }

    #[test]
    fn malformed_service_account_fields_are_refused() {
        for slice in [
            json!({"authMode": "service-account", "credentialsJsonPath": 5, "requestTimeoutMs": 1}),
            json!({"authMode": "service-account", "credentialsJsonPath": Value::Null, "requestTimeoutMs": 1}),
            json!({"authMode": "service-account", "requestTimeoutMs": 1}),
            json!({"authMode": "service-account", "credentialsJsonPath": "", "requestTimeoutMs": "slow"}),
        ] {
            assert!(
                GoogleProviderSettings::from_value(&slice).is_err(),
                "case: {slice}"
            );
        }
    }

    #[test]
    fn malformed_api_key_types_are_refused() {
        for api_key in [json!(5), json!(true), json!([])] {
            assert!(
                GoogleProviderSettings::from_value(&api_key_slice(&api_key)).is_err(),
                "case: {api_key}"
            );
        }
    }
}
