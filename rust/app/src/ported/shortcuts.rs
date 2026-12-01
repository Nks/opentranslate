//! The Rust port of `shared/shortcuts/`.

#![forbid(unsafe_code)]

use serde_json::Value;

use super::js;
use super::utf16;

const MODIFIER_LABELS: [(&str, &str); 4] = [
    ("meta", "Meta"),
    ("ctrl", "Ctrl"),
    ("alt", "Alt"),
    ("shift", "Shift"),
];

fn type_error(reason: &str) -> String {
    format!("TypeError: {reason}")
}

/// Port of `formatQuickTranslateShortcut` (`shared/shortcuts/quick-translate.ts:189`).
/// # Errors
/// Returns a `TypeError` message when `modifiers` reading throws or `map` is not callable.
pub fn format_quick_translate_shortcut(shortcut: &Value) -> Result<String, String> {
    let modifiers = js_get(shortcut, "modifiers")?;
    let items: Vec<Value> = match modifiers {
        Value::Array(items) => items,
        Value::Null => return Err(type_error("Cannot read properties of null (reading 'map')")),
        value if js::is_undefined(&value) => {
            return Err(type_error(
                "Cannot read properties of undefined (reading 'map')",
            ));
        }
        _ => return Err(type_error("shortcut.modifiers.map is not a function")),
    };
    let mut parts: Vec<Value> = items.iter().map(modifier_label).collect();
    let key = js_get(shortcut, "key")?;
    let chord = js_get(shortcut, "chord")?;
    parts.push(key.clone());
    if is_double_chord(&chord) {
        parts.push(key);
    }
    Ok(js_join(&parts, "+"))
}

/// Port of `resolveUiohookKeycode` (`shared/shortcuts/quick-translate.ts:225`).
/// # Errors
/// Returns a `TypeError` message when `key_map` is `undefined` or `null`.
pub fn resolve_uiohook_keycode(key: &str, key_map: &Value) -> Result<Option<f64>, String> {
    let candidate = js_get(key_map, key)?;
    Ok(js::as_number(&candidate))
}

fn is_double_chord(chord: &Value) -> bool {
    matches!(chord, Value::String(text) if text == "double")
}

fn modifier_label(modifier: &Value) -> Value {
    let name = value_text(modifier);
    MODIFIER_LABELS
        .iter()
        .find(|(label_name, _)| *label_name == name)
        .map_or_else(js::undefined, |(_, label)| {
            Value::String((*label).to_string())
        })
}

fn js_get(base: &Value, name: &str) -> Result<Value, String> {
    let missing = "TypeError: Cannot read properties of %s (reading '";
    if js::is_undefined(base) {
        return Err(missing.replace("%s", "undefined") + name + "')");
    }
    if base.is_null() {
        return Err(missing.replace("%s", "null") + name + "')");
    }
    Ok(match base {
        Value::Object(map) => map.get(name).cloned().unwrap_or_else(js::undefined),
        Value::Array(items) => at_or_length(items.len(), name, |position| items[position].clone()),
        Value::String(text) => {
            let units = utf16::units(text);
            at_or_length(units.len(), name, |position| {
                js::utf16_string(&units[position..=position])
            })
        }
        _ => js::undefined(),
    })
}

#[expect(
    clippy::cast_precision_loss,
    reason = "JS length is a Number under 2^53"
)]
fn at_or_length(len: usize, name: &str, at: impl Fn(usize) -> Value) -> Value {
    match index_property(name, len) {
        Some(position) => at(position),
        None if name == "length" => js::number(len as f64),
        None => js::undefined(),
    }
}

fn index_property(name: &str, len: usize) -> Option<usize> {
    let digits = !name.is_empty() && name.bytes().all(|byte| byte.is_ascii_digit());
    let canonical = digits && (name == "0" || !name.starts_with('0'));
    canonical
        .then_some(name.parse::<usize>().ok())
        .flatten()
        .filter(|position| *position < len)
}

fn value_text(value: &Value) -> String {
    if js::is_undefined(value) {
        return "undefined".to_string();
    }
    match value {
        Value::String(text) => return text.clone(),
        Value::Null => return "null".to_string(),
        Value::Bool(flag) => return if *flag { "true" } else { "false" }.to_string(),
        Value::Array(items) => return js_join(items, ","),
        _ => {}
    }
    if let Some(units) = js::string_units(value) {
        return String::from_utf16_lossy(&units);
    }
    if let Some(number) = js::as_number(value) {
        return js::number_to_string(number);
    }
    "[object Object]".to_string()
}

fn js_element_text(element: &Value) -> String {
    if element.is_null() || js::is_undefined(element) {
        return String::new();
    }
    value_text(element)
}

fn js_join(elements: &[Value], separator: &str) -> String {
    elements
        .iter()
        .map(js_element_text)
        .collect::<Vec<String>>()
        .join(separator)
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::{format_quick_translate_shortcut, resolve_uiohook_keycode, type_error};

    fn format(shortcut: &Value) -> String {
        format_quick_translate_shortcut(shortcut).unwrap_or_default()
    }

    fn fails(shortcut: &Value) -> Result<String, String> {
        format_quick_translate_shortcut(shortcut)
    }

    fn chord(modifiers: &Value, key: &Value, beats: &Value) -> Value {
        json!({"modifier": "ctrl", "modifiers": modifiers, "key": key, "chord": beats})
    }

    fn resolve(key: &str, key_map: &Value) -> Result<Option<f64>, String> {
        resolve_uiohook_keycode(key, key_map)
    }

    #[test]
    fn formats_parsed_single_and_double_chords() {
        let meta_double = chord(&json!(["meta"]), &json!("C"), &json!("double"));
        assert_eq!(format(&meta_double), "Meta+C+C");
        let ctrl_shift_t = chord(&json!(["ctrl", "shift"]), &json!("T"), &json!("single"));
        assert_eq!(format(&ctrl_shift_t), "Ctrl+Shift+T");
        let ctrl_f5 = chord(&json!(["ctrl"]), &json!("F5"), &json!("single"));
        assert_eq!(format(&ctrl_f5), "Ctrl+F5");
    }

    #[test]
    fn chord_must_be_the_string_double() {
        let caps = chord(&json!(["ctrl"]), &json!("C"), &json!("DOUBLE"));
        assert_eq!(format(&caps), "Ctrl+C");
        let numeric = chord(&json!(["ctrl"]), &json!("C"), &json!(2));
        assert_eq!(format(&numeric), "Ctrl+C");
        let no_chord = json!({"modifiers": ["ctrl"], "key": "C"});
        assert_eq!(format(&no_chord), "Ctrl+C");
    }

    #[test]
    fn unknown_or_non_string_modifiers_join_as_empty_segments() {
        let shift_k = "Ctrl++Shift+K";
        let key_k = json!("K");
        let single = json!("single");
        let hyper = chord(&json!(["ctrl", "hyper", "shift"]), &key_k, &single);
        assert_eq!(format(&hyper), shift_k);
        let mixed = chord(&json!(["ctrl", null, "shift"]), &key_k, &single);
        assert_eq!(format(&mixed), shift_k);
        let object = chord(&json!([{"a": 1}]), &json!("K"), &json!("single"));
        assert_eq!(format(&object), "+K");
        let none = chord(&json!([]), &json!("C"), &json!("single"));
        assert_eq!(format(&none), "C");
    }

    #[test]
    fn key_values_join_with_js_tostring_rules() {
        let forty_six = chord(&json!(["ctrl"]), &json!(46), &json!("single"));
        assert_eq!(format(&forty_six), "Ctrl+46");
        let huge = chord(&json!(["ctrl"]), &json!(1e21), &json!("single"));
        assert_eq!(format(&huge), "Ctrl+1e+21");
        let tenth = chord(&json!(["ctrl"]), &json!(0.1), &json!("single"));
        assert_eq!(format(&tenth), "Ctrl+0.1");
        let flag = chord(&json!(["ctrl"]), &json!(true), &json!("single"));
        assert_eq!(format(&flag), "Ctrl+true");
        let empty_key = chord(&json!(["ctrl"]), &json!(null), &json!("double"));
        assert_eq!(format(&empty_key), "Ctrl++");
        let pair = chord(&json!(["ctrl"]), &json!([1, 2]), &json!("single"));
        assert_eq!(format(&pair), "Ctrl+1,2");
        let object_key = chord(&json!(["ctrl"]), &json!({"a": 1}), &json!("single"));
        assert_eq!(format(&object_key), "Ctrl+[object Object]");
        let no_key = json!({"modifiers": ["ctrl"], "chord": "single"});
        assert_eq!(format(&no_key), "Ctrl+");
    }

    #[test]
    fn keys_pass_through_untouched() {
        let astral = chord(&json!(["ctrl"]), &json!("😀"), &json!("double"));
        assert_eq!(format(&astral), "Ctrl+😀+😀");
        let padded = chord(&json!(["ctrl"]), &json!("  padded  "), &json!("single"));
        assert_eq!(format(&padded), "Ctrl+  padded  ");
    }

    #[test]
    fn missing_or_null_shortcut_reads_modifiers() {
        let undefined_base = "Cannot read properties of undefined (reading 'modifiers')";
        let missing_map = json!({"$undefined": true});
        assert_eq!(fails(&missing_map), Err(type_error(undefined_base)));
        let null_base = "Cannot read properties of null (reading 'modifiers')";
        assert_eq!(fails(&Value::Null), Err(type_error(null_base)));
    }

    #[test]
    fn non_array_modifiers_fail_like_v8() {
        let not_fn = "shortcut.modifiers.map is not a function";
        let string_map = chord(&json!("ctrl"), &json!("C"), &json!("single"));
        assert_eq!(fails(&string_map), Err(type_error(not_fn)));
        let number_map = chord(&json!(46), &json!("C"), &json!("single"));
        assert_eq!(fails(&number_map), Err(type_error(not_fn)));
        let no_map = "Cannot read properties of undefined (reading 'map')";
        assert_eq!(fails(&json!(0)), Err(type_error(no_map)));
        let null_map = "Cannot read properties of null (reading 'map')";
        let null_mods = chord(&json!(null), &json!("C"), &json!("single"));
        assert_eq!(fails(&null_mods), Err(type_error(null_map)));
    }

    #[test]
    fn resolves_own_numeric_entries() {
        let keycode_map = json!({"C": 46, "T": 20, "F5": 63});
        assert_eq!(resolve("C", &keycode_map), Ok(Some(46.0)));
        assert_eq!(resolve("Zzz", &json!({"C": 46})), Ok(None));
        assert_eq!(resolve("C", &json!({"C": "46"})), Ok(None));
        assert_eq!(resolve("C", &json!({"C": null})), Ok(None));
        let nan = resolve("C", &json!({"C": {"$num": "NaN"}})).ok().flatten();
        assert!(nan.is_some_and(f64::is_nan));
        let neg_zero = resolve("C", &json!({"C": {"$num": "-0"}})).ok().flatten();
        assert!(neg_zero.is_some_and(f64::is_sign_negative));
        assert_eq!(resolve("0", &json!({"0": 46})), Ok(Some(46.0)));
        assert_eq!(resolve("-0", &json!({"0": 46})), Ok(None));
    }

    #[test]
    fn prototype_style_keys_read_as_null() {
        assert_eq!(resolve("toString", &json!({"C": 46})), Ok(None));
        assert_eq!(resolve("constructor", &json!({"C": 46})), Ok(None));
        assert_eq!(resolve("", &json!({"": 7, "C": 46})), Ok(Some(7.0)));
        assert_eq!(resolve("👍", &json!({"👍": 99})), Ok(Some(99.0)));
    }

    #[test]
    fn string_and_array_key_maps_expose_length_and_indexes() {
        assert_eq!(resolve("length", &json!("abcd")), Ok(Some(4.0)));
        assert_eq!(resolve("length", &json!("😀ab")), Ok(Some(4.0)));
        assert_eq!(resolve("1", &json!("abcd")), Ok(None));
        assert_eq!(resolve("C", &json!("abcd")), Ok(None));
        assert_eq!(resolve("1", &json!([46, 20])), Ok(Some(20.0)));
        assert_eq!(resolve("length", &json!([46, 20])), Ok(Some(2.0)));
        assert_eq!(resolve("01", &json!([46, 20])), Ok(None));
    }

    #[test]
    fn primitive_key_maps_read_as_null_and_null_map_throws() {
        assert_eq!(resolve("C", &json!(46)), Ok(None));
        assert_eq!(resolve("C", &json!(true)), Ok(None));
        let null_base = "Cannot read properties of null (reading 'C')";
        assert_eq!(resolve("C", &Value::Null), Err(type_error(null_base)));
        let undefined_base = "Cannot read properties of undefined (reading 'C')";
        let none_map = json!({"$undefined": true});
        assert_eq!(resolve("C", &none_map), Err(type_error(undefined_base)));
    }
}
