use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "ffi", derive(uniffi::Record))]
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Language {
    pub code: String,
    pub name: String,
    pub provider_code: String,
    pub supports_source: bool,
    pub supports_target: bool,
}

#[cfg(test)]
mod tests {
    use super::Language;
    use crate::types::test_support::assert_round_trips;

    #[test]
    fn language_round_trips_ipc_translation_116() {
        assert_round_trips::<Language>(
            r#"{"code":"es","name":"Spanish","providerCode":"es","supportsSource":true,"supportsTarget":true}"#,
        );
    }
}
