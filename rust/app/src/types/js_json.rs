use serde_json::{Number, Value};

use crate::types::js_number::JsNumber;

const LOWER_HEX: [char; 16] = [
    '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', 'a', 'b', 'c', 'd', 'e', 'f',
];

/// Compact JSON exactly as JavaScript `JSON.stringify` writes it.
#[must_use]
pub fn to_js_json(value: &Value) -> String {
    let mut out = String::new();
    write_value(&mut out, value);
    out
}

/// Indented JSON exactly as JavaScript `JSON.stringify(value, null, indent)` writes it.
#[must_use]
pub fn to_js_json_indented(value: &Value, indent: usize) -> String {
    let mut out = String::new();
    write_indented(&mut out, value, 0, indent);
    out
}

fn write_indented(out: &mut String, value: &Value, level: usize, indent: usize) {
    match value {
        Value::Object(map) if !map.is_empty() => {
            out.push_str("{\n");
            for (index, (key, item)) in map.iter().enumerate() {
                if index > 0 {
                    out.push_str(",\n");
                }
                push_pad(out, level + 1, indent);
                write_string(out, key);
                out.push_str(": ");
                write_indented(out, item, level + 1, indent);
            }
            out.push('\n');
            push_pad(out, level, indent);
            out.push('}');
        }
        Value::Array(values) if !values.is_empty() => {
            out.push_str("[\n");
            for (index, item) in values.iter().enumerate() {
                if index > 0 {
                    out.push_str(",\n");
                }
                push_pad(out, level + 1, indent);
                write_indented(out, item, level + 1, indent);
            }
            out.push('\n');
            push_pad(out, level, indent);
            out.push(']');
        }
        other => write_value(out, other),
    }
}

fn push_pad(out: &mut String, level: usize, indent: usize) {
    for _ in 0..level * indent {
        out.push(' ');
    }
}

fn write_value(out: &mut String, value: &Value) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(flag) => out.push_str(if *flag { "true" } else { "false" }),
        Value::Number(number) => out.push_str(&number_text(number)),
        Value::String(text) => write_string(out, text),
        Value::Array(values) => {
            out.push('[');
            for (index, item) in values.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                write_value(out, item);
            }
            out.push(']');
        }
        Value::Object(map) => {
            out.push('{');
            for (index, (key, item)) in map.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                write_string(out, key);
                out.push(':');
                write_value(out, item);
            }
            out.push('}');
        }
    }
}

fn number_text(number: &Number) -> String {
    match number.as_f64() {
        Some(double) if double.is_finite() => JsNumber::new(double).to_text(),
        Some(_) => "null".to_owned(),
        None => number.to_string(),
    }
}

fn write_string(out: &mut String, text: &str) {
    out.push('"');
    for character in text.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\u{c}' => out.push_str("\\f"),
            '\r' => out.push_str("\\r"),
            control if (control as u32) < 0x20 => {
                let code = control as u32;
                out.push_str("\\u00");
                out.push(LOWER_HEX[(code >> 4) as usize]);
                out.push(LOWER_HEX[(code & 0xf) as usize]);
            }
            kept => out.push(kept),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::{to_js_json, to_js_json_indented};
    use serde_json::{Value, json};

    fn parsed(text: &str) -> Value {
        serde_json::from_str(text).unwrap()
    }

    #[test]
    fn integers_and_integral_floats_print_without_fraction() {
        assert_eq!(to_js_json(&parsed("1.0")), "1");
        assert_eq!(to_js_json(&parsed("15000")), "15000");
        assert_eq!(
            to_js_json(&json!({ "debounceMs": 350.0 })),
            r#"{"debounceMs":350}"#
        );
    }

    #[test]
    fn floats_print_ecmascript_style() {
        assert_eq!(to_js_json(&parsed("600.5")), "600.5");
        assert_eq!(to_js_json(&parsed("0.95")), "0.95");
        assert_eq!(to_js_json(&parsed("1e+21")), "1e+21");
    }

    #[test]
    fn negative_zero_prints_as_zero() {
        assert_eq!(to_js_json(&parsed("-0")), "0");
        assert_eq!(to_js_json(&json!(-0.0)), "0");
    }

    #[test]
    fn nested_containers_keep_object_key_order() {
        let text = r#"{"b":1,"a":[2,{"c":null}],"z":"x"}"#;
        assert_eq!(to_js_json(&parsed(text)), text);
        assert_eq!(to_js_json(&parsed("{}")), "{}");
        assert_eq!(to_js_json(&parsed("[]")), "[]");
    }

    #[test]
    fn strings_escape_like_json_stringify() {
        assert_eq!(
            to_js_json(&json!("a\nb\tc\u{8}\u{c}\rd \"q\" \\s\u{0}\u{1f}")),
            r#""a\nb\tc\b\f\rd \"q\" \\s\u0000\u001f""#
        );
        assert_eq!(to_js_json(&json!("\u{7f}")), "\"\u{7f}\"");
    }

    #[test]
    fn non_ascii_passes_through_including_line_separators() {
        assert_eq!(to_js_json(&json!("héllo 日本 🎉")), "\"héllo 日本 🎉\"");
        assert_eq!(
            to_js_json(&json!("a\u{2028}b\u{2029}c")),
            "\"a\u{2028}b\u{2029}c\""
        );
    }

    #[test]
    fn indented_two_space_matches_stringify_shape() {
        assert_eq!(
            to_js_json_indented(&json!({"a":{"b":1},"c":[1.0,{}],"d":[],"e":[]}), 2),
            "{\n  \"a\": {\n    \"b\": 1\n  },\n  \"c\": [\n    1,\n    {}\n  ],\n  \"d\": [],\n  \"e\": []\n}"
        );
    }

    #[test]
    fn indented_top_level_scalars_and_numbers() {
        assert_eq!(to_js_json_indented(&json!(5), 2), "5");
        assert_eq!(to_js_json_indented(&json!("a\nb"), 2), "\"a\\nb\"");
        assert_eq!(
            to_js_json_indented(&json!([2.0, 1e21]), 2),
            "[\n  2,\n  1e+21\n]"
        );
    }

    #[test]
    fn indented_primitives_match_compact() {
        for text in ["1.0", "600.5", "1e+21", "true", "null", "\"a\\nb\""] {
            let value = parsed(text);
            assert_eq!(
                to_js_json_indented(&value, 2),
                to_js_json(&value),
                "case: {text}"
            );
        }
    }

    #[test]
    fn indented_keeps_first_insertion_key_order() {
        let value = parsed(r#"{"z":{"cipher":"x","lastUpdated":"t"},"a":[]}"#);
        assert_eq!(
            to_js_json_indented(&value, 2),
            "{\n  \"z\": {\n    \"cipher\": \"x\",\n    \"lastUpdated\": \"t\"\n  },\n  \"a\": []\n}"
        );
    }

    #[test]
    fn whole_document_matches_stringify_compact() {
        let doc = json!({
            "id": "5f7f0d2a",
            "sourceText": 42,
            "translatedText": null,
            "ok": true,
            "off": false,
            "list": [1.0, 2, 3.5],
            "nested": { "empty": {}, "deep": { "n": 1e21 } }
        });
        assert_eq!(
            to_js_json(&doc),
            r#"{"id":"5f7f0d2a","sourceText":42,"translatedText":null,"ok":true,"off":false,"list":[1,2,3.5],"nested":{"empty":{},"deep":{"n":1e+21}}}"#
        );
    }
}
