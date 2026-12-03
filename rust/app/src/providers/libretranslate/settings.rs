use std::time::Duration;

use crate::error::{CoreError, ErrorCategory};
use crate::http::app_message_error;
use crate::settings::url::{ENDPOINT_NON_EMPTY_MESSAGE, endpoint_url_value};
use crate::types::settings::LibreSettings;

#[derive(Debug)]
pub(crate) struct LibreTranslateSettings {
    pub(crate) endpoint: String,
    pub(crate) request_timeout: Duration,
    pub(crate) allow_self_signed_tls: bool,
}

impl LibreTranslateSettings {
    pub(crate) fn from_settings(settings: &LibreSettings) -> Result<Self, CoreError> {
        validate_endpoint(&settings.endpoint)?;
        Ok(Self {
            endpoint: settings.endpoint.clone(),
            request_timeout: Duration::from_millis(u64::from(settings.request_timeout_ms)),
            allow_self_signed_tls: settings.allow_self_signed_tls,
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

#[cfg(test)]
mod tests {
    use super::LibreTranslateSettings;
    use crate::error::ErrorCategory;
    use crate::types::settings::LibreSettings;
    use std::time::Duration;

    fn slice_with(endpoint: &str) -> LibreSettings {
        LibreSettings {
            enabled: true,
            endpoint: endpoint.to_owned(),
            api_key: None,
            request_timeout_ms: 15_000,
            allow_self_signed_tls: false,
        }
    }

    #[test]
    fn reads_the_validated_libre_slice() {
        let settings = LibreTranslateSettings::from_settings(&LibreSettings {
            enabled: true,
            endpoint: "http://127.0.0.1:9".to_owned(),
            api_key: None,
            request_timeout_ms: 15_000,
            allow_self_signed_tls: true,
        })
        .unwrap();
        assert_eq!(settings.endpoint, "http://127.0.0.1:9");
        assert_eq!(settings.request_timeout, Duration::from_secs(15));
        assert!(settings.allow_self_signed_tls);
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
            let error = LibreTranslateSettings::from_settings(&slice_with(endpoint)).unwrap_err();
            assert_eq!(error.category(), ErrorCategory::InternalAppError);
            assert_eq!(error.message(), text, "case: {endpoint}");
        }
    }

    #[test]
    fn a_rule_passing_endpoint_text_is_carried_into_the_client_unchanged() {
        let settings =
            LibreTranslateSettings::from_settings(&slice_with("http://127.0.0.1:9/deploy/"))
                .unwrap();
        assert_eq!(settings.endpoint, "http://127.0.0.1:9/deploy/");
    }
}
