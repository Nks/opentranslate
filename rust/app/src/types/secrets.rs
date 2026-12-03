use std::fmt;

use serde::{Deserialize, Serialize};

pub const REDACTED: &str = "<redacted>";

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SecretsSetRequest {
    pub provider_id: String,
    pub secret: String,
}

impl fmt::Debug for SecretsSetRequest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SecretsSetRequest")
            .field("provider_id", &self.provider_id)
            .field("secret", &REDACTED)
            .finish()
    }
}

#[cfg_attr(feature = "ffi", derive(uniffi::Record))]
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SecretsSetResponse {
    pub stored: bool,
    pub ephemeral: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SecretsTestRequest {
    pub provider_id: String,
}

#[cfg_attr(feature = "ffi", derive(uniffi::Record))]
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SecretsTestResponse {
    pub present: bool,
    pub last_updated: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::{
        REDACTED, SecretsSetRequest, SecretsSetResponse, SecretsTestRequest, SecretsTestResponse,
    };
    use crate::types::test_support::assert_round_trips;

    #[test]
    fn secrets_requests_and_responses_round_trip_ipc_storage_548() {
        assert_round_trips::<SecretsSetRequest>(
            r#"{"providerId":"libretranslate","secret":"secret-value"}"#,
        );
        assert_round_trips::<SecretsSetResponse>(r#"{"stored":true,"ephemeral":true}"#);
        assert_round_trips::<SecretsTestRequest>(r#"{"providerId":"google"}"#);
        assert_round_trips::<SecretsTestResponse>(r#"{"present":false,"lastUpdated":null}"#);
        assert_round_trips::<SecretsTestResponse>(
            r#"{"present":true,"lastUpdated":"2023-11-14T22:13:20.000Z"}"#,
        );
    }

    #[test]
    fn set_requests_reject_everything_that_is_not_two_strings() {
        for payload in [
            r#"{"providerId":42,"secret":"s"}"#,
            r#"{"providerId":"libretranslate","secret":7}"#,
            r#"{"providerId":null,"secret":true}"#,
            r#"{"providerId":"libretranslate","secret":{"a":1}}"#,
            r#"{"providerId":"libretranslate","secret":[1]}"#,
            r#"{"providerId":"libretranslate"}"#,
            r#"{"providerId":"libretranslate","secret":null}"#,
            r#"{"secret":"s"}"#,
            r"{}",
        ] {
            let parse: Result<SecretsSetRequest, _> = serde_json::from_str(payload);
            assert!(parse.is_err(), "case: {payload}");
        }
    }

    #[test]
    fn test_requests_reject_everything_that_is_not_one_string() {
        for payload in [
            r#"{"providerId":42}"#,
            r#"{"providerId":[]}"#,
            r#"{"providerId":null}"#,
            r"{}",
        ] {
            let parse: Result<SecretsTestRequest, _> = serde_json::from_str(payload);
            assert!(parse.is_err(), "case: {payload}");
        }
    }

    #[test]
    fn the_set_request_debug_never_shows_the_secret() {
        let request = SecretsSetRequest {
            provider_id: "libretranslate".to_owned(),
            secret: "sup3r-secret-material".to_owned(),
        };
        let text = format!("{request:?}");
        assert!(!text.contains("sup3r-secret-material"), "leaked: {text}");
        assert!(text.contains(REDACTED));
        assert!(text.contains("libretranslate"));
    }
}
