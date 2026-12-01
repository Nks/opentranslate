#![allow(clippy::module_name_repetitions)]

pub mod documents;
pub mod history;
pub mod js_json;
pub mod js_number;
pub mod languages;
pub mod providers;
pub mod quick_translate;
pub mod secrets;
pub mod settings;
pub mod translation;

use crate::types::js_number::JsNumber;
use serde::de::{Deserialize, Deserializer};
use serde_json::Value;

pub(crate) fn deserialize_present_value<'de, D>(deserializer: D) -> Result<Option<Value>, D::Error>
where
    D: Deserializer<'de>,
{
    Value::deserialize(deserializer).map(Some)
}

/// Reproduces JavaScript template-literal conversion: `${value}` in the shipped app.
#[must_use]
pub fn js_template_string(value: Option<&Value>) -> String {
    match value {
        None => "undefined".to_owned(),
        Some(inner) => js_value_to_string(inner),
    }
}

fn js_value_to_string(value: &Value) -> String {
    match value {
        Value::Null => "null".to_owned(),
        Value::Bool(flag) => flag.to_string(),
        Value::String(text) => text.clone(),
        Value::Number(number) => match number.as_f64() {
            Some(double) => JsNumber::new(double).to_text(),
            None => number.to_string(),
        },
        Value::Array(values) => js_array_join(values),
        Value::Object(_) => "[object Object]".to_owned(),
    }
}

fn js_array_join(values: &[Value]) -> String {
    values
        .iter()
        .map(|value| match value {
            Value::Null => String::new(),
            Value::Array(nested) => js_array_join(nested),
            other => js_value_to_string(other),
        })
        .collect::<Vec<String>>()
        .join(",")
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

#[cfg(test)]
mod tests {
    use super::js_template_string;
    use serde_json::Value;

    #[test]
    fn js_template_string_reproduces_template_literal_conversion() {
        assert_eq!(js_template_string(None), "undefined");
        let cases: [(&str, &str); 15] = [
            ("null", "null"),
            ("true", "true"),
            ("false", "false"),
            (r#""hello""#, "hello"),
            ("350", "350"),
            ("600.5", "600.5"),
            ("1e+21", "1e+21"),
            ("[1,2,3]", "1,2,3"),
            ("[1,null,2]", "1,,2"),
            ("[[1,2],3]", "1,2,3"),
            ("[null,[]]", ","),
            ("[]", ""),
            (r#"[{"a":1},"x"]"#, "[object Object],x"),
            (r#"{"a":1,"b":[2]}"#, "[object Object]"),
            ("{}", "[object Object]"),
        ];
        for (json, expected) in cases {
            let value: Value = serde_json::from_str(json).unwrap();
            assert_eq!(js_template_string(Some(&value)), expected, "case: {json}");
        }
    }
}
