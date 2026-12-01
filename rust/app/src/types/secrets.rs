use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const REDACTED: &str = "<redacted>";

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SecretsSetRequest {
    #[serde(
        default,
        deserialize_with = "crate::types::deserialize_present_value",
        skip_serializing_if = "Option::is_none"
    )]
    pub provider_id: Option<Value>,
    #[serde(
        default,
        deserialize_with = "crate::types::deserialize_present_value",
        skip_serializing_if = "Option::is_none"
    )]
    pub secret: Option<Value>,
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
    #[serde(
        default,
        deserialize_with = "crate::types::deserialize_present_value",
        skip_serializing_if = "Option::is_none"
    )]
    pub provider_id: Option<Value>,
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
    use super::{SecretsSetRequest, SecretsSetResponse, SecretsTestRequest, SecretsTestResponse};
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
    fn secrets_requests_accept_unvalidated_values_ipc_storage_545() {
        assert_round_trips::<SecretsSetRequest>(r#"{"providerId":42,"secret":{"a":1}}"#);
        assert_round_trips::<SecretsSetRequest>(r#"{"providerId":null,"secret":true}"#);
        assert_round_trips::<SecretsSetRequest>("{}");
        assert_round_trips::<SecretsTestRequest>(r#"{"providerId":[]}"#);
        assert_round_trips::<SecretsTestRequest>("{}");
        let parsed: SecretsSetRequest =
            serde_json::from_str(r#"{"providerId":42,"secret":7}"#).unwrap();
        assert_eq!(
            serde_json::to_value(&parsed).unwrap(),
            serde_json::json!({ "providerId": 42, "secret": 7 })
        );
    }
}
