#![allow(clippy::module_name_repetitions)]

pub mod documents;
pub mod history;
pub mod languages;
pub mod providers;
pub mod quick_translate;
pub mod secrets;
pub mod settings;
pub mod translation;

use serde::de::{Deserialize, Deserializer};
use serde_json::Value;

pub(crate) fn deserialize_present_value<'de, D>(deserializer: D) -> Result<Option<Value>, D::Error>
where
    D: Deserializer<'de>,
{
    Value::deserialize(deserializer).map(Some)
}

#[cfg(test)]
pub(crate) mod test_support {
    use serde_json::Value;

    pub(crate) fn assert_round_trips<T>(json: &str)
    where
        T: serde::Serialize + serde::de::DeserializeOwned,
    {
        let original: Value = serde_json::from_str(json).unwrap();
        let parsed: T = serde_json::from_value(original.clone()).unwrap();
        assert_eq!(serde_json::to_value(&parsed).unwrap(), original);
    }
}
