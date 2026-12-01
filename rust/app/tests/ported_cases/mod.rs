//! Replay harness for the recorded cases of the folded units.

use opentranslate_core::ported::js;
use serde_json::{Map, Value};

pub(crate) type Dispatch =
    for<'name, 'args> fn(&'name str, &'args [Value], usize) -> Result<Value, String>;

pub(crate) fn replay(unit: &str, cases_text: &str, expected_cases: usize, dispatch: Dispatch) {
    let mut passed = 0usize;
    for (index, line) in cases_text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        check_case(line, index + 1, dispatch);
        passed += 1;
    }
    assert_eq!(
        passed, expected_cases,
        "expected {expected_cases} {unit} cases, saw {passed}"
    );
    println!("{unit}: replayed {passed} cases");
}

fn check_case(line: &str, number: usize, dispatch: Dispatch) {
    let case: Value = serde_json::from_str(line)
        .unwrap_or_else(|err| panic!("case {number}: not valid JSON: {err}"));
    let Some(map) = case.as_object() else {
        panic!("case {number}: not a JSON object");
    };
    for key in map.keys() {
        assert!(
            matches!(
                key.as_str(),
                "fn" | "args" | "ok" | "error" | "error_type" | "post"
            ),
            "case {number}: unknown key {key}"
        );
    }
    let name = field_str(map, "fn", number);
    let Some(args) = map.get("args").and_then(Value::as_array) else {
        panic!("case {number} ({name}): args is not an array");
    };
    for argument in args {
        walk_markers(name, argument, number);
    }
    let outcome = dispatch(name, args, number);
    if let Some(expected) = map.get("ok") {
        walk_markers(name, expected, number);
        match outcome {
            Ok(actual) => assert_eq!(
                actual,
                *expected,
                "case {number} ({name}) wrong result: {}",
                compact(line)
            ),
            Err(err) => {
                panic!("case {number} ({name}) expected ok {expected}, port returned Err: {err}")
            }
        }
        return;
    }
    let error = field_str(map, "error", number);
    let error_type = field_str(map, "error_type", number);
    let expected = format!("{error_type}: {error}");
    match outcome {
        Err(err) => assert_eq!(
            err,
            expected,
            "case {number} ({name}) wrong error: {}",
            compact(line)
        ),
        Ok(actual) => {
            panic!("case {number} ({name}) expected Err {expected}, port returned Ok: {actual}")
        }
    }
}

fn field_str<'record>(map: &'record Map<String, Value>, key: &str, number: usize) -> &'record str {
    map.get(key)
        .and_then(Value::as_str)
        .unwrap_or_else(|| panic!("case {number} has no string field {key}"))
}

fn walk_markers(name: &str, value: &Value, number: usize) {
    if let Value::Array(items) = value {
        for item in items {
            walk_markers(name, item, number);
        }
    }
    if let Value::Object(map) = value {
        if map.len() == 1
            && let (Some(key), Some(payload)) = (map.keys().next(), map.values().next())
            && key.starts_with('$')
        {
            check_marker(name, key, payload, number);
        }
        for item in map.values() {
            walk_markers(name, item, number);
        }
    }
}

fn check_marker(name: &str, marker: &str, payload: &Value, number: usize) {
    let known = match marker {
        "$undefined" => matches!(payload, Value::Bool(true)),
        "$num" => matches!(
            payload.as_str(),
            Some("NaN" | "Infinity" | "-Infinity" | "-0")
        ),
        _ => false,
    };
    assert!(
        known,
        "case {number} ({name}) carries unknown marker {marker} with payload {payload}"
    );
}

pub(crate) fn string_arg(args: &[Value], index: usize, number: usize) -> String {
    let value = arg_value(args, index);
    assert!(
        !js::is_undefined(&value),
        "case {number}: missing string argument {index}"
    );
    match value {
        Value::String(text) => text,
        other => panic!("case {number}: expected string argument {index}, got {other}"),
    }
}

pub(crate) fn arg_value(args: &[Value], index: usize) -> Value {
    args.get(index).cloned().unwrap_or_else(js::undefined)
}

pub(crate) fn option_value<T>(value: Option<T>, to_value: impl FnOnce(T) -> Value) -> Value {
    value.map_or(Value::Null, to_value)
}

fn compact(line: &str) -> String {
    let mut text: String = line.chars().take(200).collect();
    if line.chars().count() > 200 {
        text.push_str("...");
    }
    text
}
