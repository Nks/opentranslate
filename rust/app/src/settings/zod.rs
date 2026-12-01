use serde_json::Value;

pub(crate) const TOO_SMALL_STRING: &str = "Too small: expected string to have >=1 characters";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ZodIssue {
    pub path: Vec<String>,
    pub message: String,
}

impl ZodIssue {
    #[must_use]
    pub fn path_label(&self) -> String {
        self.path.join(".")
    }

    pub(crate) fn push(issues: &mut Vec<ZodIssue>, path: &[String], message: impl Into<String>) {
        issues.push(Self {
            path: path.to_vec(),
            message: message.into(),
        });
    }
}

pub(crate) fn sub_path(path: &[String], segment: &str) -> Vec<String> {
    let mut sub = path.to_vec();
    sub.push(segment.to_owned());
    sub
}

pub(crate) fn js_type_name(value: &Value) -> String {
    match value {
        Value::Null => "null".to_owned(),
        Value::Bool(_) => "boolean".to_owned(),
        Value::String(_) => "string".to_owned(),
        Value::Number(number) => match number.as_f64() {
            Some(double) if double.is_nan() => "NaN".to_owned(),
            Some(double) if double.is_infinite() && double.is_sign_positive() => {
                "Infinity".to_owned()
            }
            Some(double) if double.is_infinite() => "-Infinity".to_owned(),
            _ => "number".to_owned(),
        },
        Value::Array(_) => "array".to_owned(),
        Value::Object(_) => "object".to_owned(),
    }
}

pub(crate) fn invalid_type(expected: &str, received: &Value) -> String {
    format!(
        "Invalid input: expected {expected}, received {}",
        js_type_name(received)
    )
}

pub(crate) fn invalid_option(allowed: &[&str]) -> String {
    let options: Vec<String> = allowed
        .iter()
        .map(|option| format!("\"{option}\""))
        .collect();
    format!("Invalid option: expected one of {}", options.join("|"))
}

pub(crate) fn check_bool(
    value: &Value,
    path: &[String],
    issues: &mut Vec<ZodIssue>,
) -> Option<Value> {
    match value {
        Value::Bool(_) => Some(value.clone()),
        other => {
            ZodIssue::push(issues, path, invalid_type("boolean", other));
            None
        }
    }
}

pub(crate) fn check_enum(
    value: &Value,
    allowed: &[&str],
    path: &[String],
    issues: &mut Vec<ZodIssue>,
) -> Option<Value> {
    match value {
        Value::String(text) if allowed.contains(&text.as_str()) => Some(value.clone()),
        _ => {
            ZodIssue::push(issues, path, invalid_option(allowed));
            None
        }
    }
}

pub(crate) fn check_string(
    value: &Value,
    path: &[String],
    issues: &mut Vec<ZodIssue>,
) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        other => {
            ZodIssue::push(issues, path, invalid_type("string", other));
            None
        }
    }
}

pub(crate) fn check_string_min_one(
    value: &Value,
    path: &[String],
    issues: &mut Vec<ZodIssue>,
) -> Option<String> {
    let text = check_string(value, path, issues)?;
    if text.is_empty() {
        ZodIssue::push(issues, path, TOO_SMALL_STRING.to_owned());
        return None;
    }
    Some(text)
}

pub(crate) fn check_nullable_string(
    value: &Value,
    path: &[String],
    issues: &mut Vec<ZodIssue>,
) -> Option<Value> {
    if value.is_null() {
        return Some(Value::Null);
    }
    check_string(value, path, issues).map(Value::String)
}

pub(crate) fn check_nullable_string_min_one(
    value: &Value,
    path: &[String],
    issues: &mut Vec<ZodIssue>,
) -> Option<Value> {
    if value.is_null() {
        return Some(Value::Null);
    }
    check_string_min_one(value, path, issues).map(Value::String)
}

pub(crate) const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;

fn is_integral(double: f64) -> bool {
    (double.fract() + 0.0).to_bits() == 0.0_f64.to_bits()
}

pub(crate) fn check_number_int_range_inclusive(
    value: &Value,
    path: &[String],
    issues: &mut Vec<ZodIssue>,
    min: f64,
    max: f64,
) -> Option<Value> {
    check_number_inner(value, path, issues, Some(min), Some(max))
}

pub(crate) fn check_number_int_positive(
    value: &Value,
    path: &[String],
    issues: &mut Vec<ZodIssue>,
) -> Option<Value> {
    check_number_inner(value, path, issues, None, None)
}

fn check_number_inner(
    value: &Value,
    path: &[String],
    issues: &mut Vec<ZodIssue>,
    min: Option<f64>,
    max: Option<f64>,
) -> Option<Value> {
    let Some(double) = number_value(value) else {
        ZodIssue::push(issues, path, invalid_type("number", value));
        return None;
    };
    if !double.is_finite() {
        ZodIssue::push(issues, path, invalid_type("number", value));
        return None;
    }
    if !is_integral(double) {
        ZodIssue::push(
            issues,
            path,
            "Invalid input: expected int, received number".to_owned(),
        );
        return None;
    }
    if double > MAX_SAFE_INTEGER {
        ZodIssue::push(
            issues,
            path,
            "Too big: expected int to be <=9007199254740991".to_owned(),
        );
    } else if double < -MAX_SAFE_INTEGER {
        ZodIssue::push(
            issues,
            path,
            "Too small: expected int to be >=-9007199254740991".to_owned(),
        );
    }
    match min {
        Some(min) => {
            if double < min {
                ZodIssue::push(
                    issues,
                    path,
                    format!("Too small: expected number to be >={min}"),
                );
            }
        }
        None => {
            if double <= 0.0 {
                ZodIssue::push(
                    issues,
                    path,
                    "Too small: expected number to be >0".to_owned(),
                );
            }
        }
    }
    if let Some(max) = max
        && double > max
    {
        ZodIssue::push(
            issues,
            path,
            format!("Too big: expected number to be <={max}"),
        );
    }
    Some(value.clone())
}

pub(crate) fn number_value(value: &Value) -> Option<f64> {
    value.as_number().and_then(serde_json::Number::as_f64)
}

pub(crate) fn js_trim(text: &str) -> &str {
    let start = text
        .char_indices()
        .find(|(_, ch)| !js_is_whitespace(*ch))
        .map_or(text.len(), |(index, _)| index);
    let end = text
        .char_indices()
        .rfind(|(_, ch)| !js_is_whitespace(*ch))
        .map_or(start, |(index, ch)| index + ch.len_utf8());
    &text[start..end]
}

fn js_is_whitespace(ch: char) -> bool {
    matches!(
        ch,
        '\u{0009}' | '\u{000B}' | '\u{000C}' | '\u{0020}' | '\u{00A0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200A}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202F}'
                | '\u{205F}'
                | '\u{3000}'
                | '\u{FEFF}'
    )
}

pub(crate) fn strip_tabs_and_newlines(text: &str) -> String {
    text.chars()
        .filter(|ch| *ch != '\t' && *ch != '\n' && *ch != '\r')
        .collect()
}
