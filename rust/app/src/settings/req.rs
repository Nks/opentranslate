use serde_json::{Map, Value};

use crate::settings::zod::{
    ZodIssue, check_bool, check_enum, check_nullable_string, check_nullable_string_min_one,
    check_number_int_positive, check_number_int_range_inclusive, invalid_option, invalid_type,
    sub_path,
};

pub(crate) fn undefined_issue(expected: &str) -> String {
    format!("Invalid input: expected {expected}, received undefined")
}

pub(crate) fn push_issue(issues: &mut Vec<ZodIssue>, path: &[String], message: String) {
    ZodIssue::push(issues, path, message);
}

pub(crate) fn req_bool(
    map: &Map<String, Value>,
    name: &str,
    path: &[String],
    issues: &mut Vec<ZodIssue>,
) -> Option<Value> {
    let key = sub_path(path, name);
    match map.get(name) {
        None => {
            push_issue(issues, &key, undefined_issue("boolean"));
            None
        }
        Some(value) => check_bool(value, &key, issues),
    }
}

pub(crate) fn req_enum(
    map: &Map<String, Value>,
    name: &str,
    allowed: &[&str],
    path: &[String],
    issues: &mut Vec<ZodIssue>,
) -> Option<Value> {
    let key = sub_path(path, name);
    match map.get(name) {
        None => {
            push_issue(issues, &key, invalid_option(allowed));
            None
        }
        Some(value) => check_enum(value, allowed, &key, issues),
    }
}

pub(crate) fn req_string_any(
    map: &Map<String, Value>,
    name: &str,
    path: &[String],
    issues: &mut Vec<ZodIssue>,
) -> Option<Value> {
    let key = sub_path(path, name);
    match map.get(name) {
        None => {
            push_issue(issues, &key, undefined_issue("string"));
            None
        }
        Some(Value::String(text)) => Some(Value::String(text.clone())),
        Some(other) => {
            push_issue(issues, &key, invalid_type("string", other));
            None
        }
    }
}

pub(crate) fn req_nullable_string_any(
    map: &Map<String, Value>,
    name: &str,
    path: &[String],
    issues: &mut Vec<ZodIssue>,
) -> Option<Value> {
    let key = sub_path(path, name);
    match map.get(name) {
        None => {
            push_issue(issues, &key, undefined_issue("string"));
            None
        }
        Some(value) => check_nullable_string(value, &key, issues),
    }
}

pub(crate) fn req_nullable_string_min_one(
    map: &Map<String, Value>,
    name: &str,
    path: &[String],
    issues: &mut Vec<ZodIssue>,
) -> Option<Value> {
    let key = sub_path(path, name);
    match map.get(name) {
        None => {
            push_issue(issues, &key, undefined_issue("string"));
            None
        }
        Some(value) => check_nullable_string_min_one(value, &key, issues),
    }
}

pub(crate) fn req_debounce_ms(
    map: &Map<String, Value>,
    name: &str,
    path: &[String],
    issues: &mut Vec<ZodIssue>,
) -> Option<Value> {
    let key = sub_path(path, name);
    match map.get(name) {
        None => {
            push_issue(issues, &key, undefined_issue("number"));
            None
        }
        Some(value) => check_number_int_range_inclusive(value, &key, issues, 0.0, 5000.0),
    }
}

pub(crate) fn req_number_int_positive(
    map: &Map<String, Value>,
    name: &str,
    path: &[String],
    issues: &mut Vec<ZodIssue>,
) -> Option<Value> {
    let key = sub_path(path, name);
    match map.get(name) {
        None => {
            push_issue(issues, &key, undefined_issue("number"));
            None
        }
        Some(value) => check_number_int_positive(value, &key, issues),
    }
}

pub(crate) fn req_object<'a>(
    map: &'a Map<String, Value>,
    name: &str,
    path: &[String],
    issues: &mut Vec<ZodIssue>,
) -> Option<&'a Map<String, Value>> {
    let key = sub_path(path, name);
    match map.get(name) {
        None => {
            push_issue(issues, &key, undefined_issue("object"));
            None
        }
        Some(Value::Object(inner)) => Some(inner),
        Some(other) => {
            push_issue(issues, &key, invalid_type("object", other));
            None
        }
    }
}
