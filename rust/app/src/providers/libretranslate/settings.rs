use std::time::Duration;

use serde_json::Value;

use crate::error::{CoreError, ErrorCategory};
use crate::http::app_message_error;
use crate::settings::url::{ENDPOINT_NON_EMPTY_MESSAGE, endpoint_url_value};

#[derive(Debug)]
pub(crate) struct LibreTranslateSettings {
    pub(crate) endpoint: String,
    pub(crate) request_timeout: Duration,
    pub(crate) allow_self_signed_tls: bool,
}

impl LibreTranslateSettings {
    pub(crate) fn from_value(settings: &Value) -> Result<Self, CoreError> {
        let endpoint = settings
            .get("endpoint")
            .and_then(Value::as_str)
            .ok_or_else(unvalidated_settings)?;
        validate_endpoint(endpoint)?;
        let request_timeout_ms = settings
            .get("requestTimeoutMs")
            .and_then(Value::as_u64)
            .ok_or_else(unvalidated_settings)?;
        let allow_self_signed_tls = settings
            .get("allowSelfSignedTls")
            .and_then(Value::as_bool)
            .ok_or_else(unvalidated_settings)?;
        Ok(Self {
            endpoint: endpoint.to_owned(),
            request_timeout: Duration::from_millis(request_timeout_ms),
            allow_self_signed_tls,
        })
    }
}

fn validate_endpoint(endpoint: &str) -> Result<(), CoreError> {
    let refusal = |text: &str| app_message_error(ErrorCategory::InternalAppError, text);
    if endpoint.is_empty() {
        return Err(refusal(ENDPOINT_NON_EMPTY_MESSAGE));
    }
    endpoint_url_value(endpoint).map_err(|err| refusal(err.message()))?;
    Ok(())
}

fn unvalidated_settings() -> CoreError {
    app_message_error(
        ErrorCategory::InternalAppError,
        "libretranslate: adapter built without a validated provider settings slice",
    )
}

#[cfg(test)]
mod tests {
    use super::LibreTranslateSettings;
    use crate::error::ErrorCategory;
    use serde_json::json;
    use std::time::Duration;

    #[test]
    fn reads_the_validated_libre_slice() {
        let settings = LibreTranslateSettings::from_value(&json!({
            "enabled": true,
            "endpoint": "http://127.0.0.1:9",
            "apiKey": null,
            "requestTimeoutMs": 15000,
            "allowSelfSignedTls": true,
        }))
        .unwrap();
        assert_eq!(settings.endpoint, "http://127.0.0.1:9");
        assert_eq!(settings.request_timeout, Duration::from_secs(15));
        assert!(settings.allow_self_signed_tls);
    }

    #[test]
    fn malformed_slice_is_refused_honestly() {
        for value in [
            json!(null),
            json!({}),
            json!({"endpoint": 5, "requestTimeoutMs": 1, "allowSelfSignedTls": false}),
            json!({"endpoint": "http://x", "requestTimeoutMs": "slow", "allowSelfSignedTls": false}),
            json!({"endpoint": "http://x", "requestTimeoutMs": 1, "allowSelfSignedTls": "yes"}),
        ] {
            let error = LibreTranslateSettings::from_value(&value).unwrap_err();
            assert_eq!(error.category(), ErrorCategory::InternalAppError);
            assert_eq!(
                error.parts().message,
                "libretranslate: adapter built without a validated provider settings slice"
            );
        }
    }

    fn slice_with(endpoint: &str) -> serde_json::Value {
        json!({
            "enabled": true,
            "endpoint": endpoint,
            "requestTimeoutMs": 15000,
            "allowSelfSignedTls": false,
        })
    }

    #[test]
    fn an_endpoint_outside_the_rule_refuses_the_adapter_with_the_field_text() {
        for (endpoint, text) in [
            (
                "http://127.0.0.1:9/api?mode=xml",
                "endpoint must not carry user info, query or fragment",
            ),
            (
                "http://user:pw@127.0.0.1:9",
                "endpoint must not carry user info, query or fragment",
            ),
            ("ftp://127.0.0.1:9", "endpoint must use http or https"),
            ("", "endpoint must be a non-empty string"),
            ("not a url", "Invalid URL"),
        ] {
            let error = LibreTranslateSettings::from_value(&slice_with(endpoint)).unwrap_err();
            assert_eq!(error.category(), ErrorCategory::InternalAppError);
            assert_eq!(error.parts().message, text, "case: {endpoint}");
            assert_eq!(error.parts().app_text, text);
        }
    }

    #[test]
    fn a_rule_passing_endpoint_text_is_carried_into_the_client_unchanged() {
        let settings =
            LibreTranslateSettings::from_value(&slice_with("http://127.0.0.1:9/deploy/")).unwrap();
        assert_eq!(settings.endpoint, "http://127.0.0.1:9/deploy/");
    }
}
