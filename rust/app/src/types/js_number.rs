use serde::de::{Deserialize, Deserializer};
use serde::ser::{Serialize, Serializer};
use serde_json::value::RawValue;

/// A JavaScript number: serializes as `JSON.stringify` writes it and reads any JSON number.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JsNumber(f64);

impl JsNumber {
    #[must_use]
    pub const fn new(value: f64) -> Self {
        Self(value)
    }

    #[must_use]
    pub const fn value(self) -> f64 {
        self.0
    }

    #[must_use]
    pub fn to_text(self) -> String {
        let mut buffer = ryu_js::Buffer::new();
        buffer.format(self.0).to_owned()
    }
}

impl Serialize for JsNumber {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if !self.0.is_finite() {
            return serializer.serialize_none();
        }
        let raw = RawValue::from_string(self.to_text())
            .map_err(<S::Error as serde::ser::Error>::custom)?;
        raw.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for JsNumber {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let number = serde_json::Number::deserialize(deserializer)?;
        match number.as_f64() {
            Some(value) => Ok(Self(value)),
            None => Err(<D::Error as serde::de::Error>::custom(
                "not a finite JSON number",
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::JsNumber;
    use serde_json::json;

    fn to_text(value: f64) -> String {
        serde_json::to_string(&JsNumber::new(value)).unwrap()
    }

    #[test]
    fn integral_float_prints_without_fraction() {
        assert_eq!(to_text(350.0), "350");
        assert_eq!(to_text(15000.0), "15000");
        assert_eq!(to_text(0.0), "0");
    }

    #[test]
    fn non_integral_prints_ecmascript_style() {
        assert_eq!(to_text(600.5), "600.5");
        assert_eq!(to_text(0.95), "0.95");
    }

    #[test]
    fn javascript_exponents_and_negative_zero() {
        assert_eq!(to_text(1e21), "1e+21");
        assert_eq!(to_text(-0.0), "0");
    }

    #[test]
    fn non_finite_becomes_null_like_stringify() {
        assert_eq!(to_text(f64::NAN), "null");
        assert_eq!(to_text(f64::INFINITY), "null");
        assert_eq!(to_text(f64::NEG_INFINITY), "null");
    }

    #[test]
    fn deserializes_from_int_float_and_value() {
        let from_int: JsNumber = serde_json::from_str("350").unwrap();
        assert_eq!(from_int.value(), 350.0);
        let from_float: JsNumber = serde_json::from_str("350.0").unwrap();
        assert_eq!(from_float.value(), 350.0);
        let from_value: JsNumber = serde_json::from_value(json!(350)).unwrap();
        assert_eq!(from_value, JsNumber::new(350.0));
    }

    #[test]
    fn parses_decimal_text_to_the_nearest_double() {
        for text in [
            "2.2250738585072011e-308",
            "0.30000000000000004",
            "1.7976931348623157e308",
            "5e-324",
        ] {
            let parsed: JsNumber = serde_json::from_str(text).unwrap();
            let expected: f64 = text.parse().unwrap();
            assert_eq!(parsed.value().to_bits(), expected.to_bits(), "{text}");
        }
    }

    #[test]
    fn integral_stays_an_integer_number_in_a_value() {
        #[derive(serde::Serialize, serde::Deserialize)]
        struct Holder {
            n: JsNumber,
        }
        let original = json!({ "n": 350 });
        let holder: Holder = serde_json::from_value(original.clone()).unwrap();
        assert_eq!(serde_json::to_value(holder).unwrap(), original);
    }
}
