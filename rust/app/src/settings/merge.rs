use serde_json::{Map, Value};

use crate::error::{CoreError, ErrorParts};
use crate::settings::defaults;
use crate::settings::slices::{self, SliceDescriptor};
use crate::settings::zod::ZodIssue;

pub(crate) fn merge_settings_file(
    current: &Value,
    patch_app: Option<&Value>,
    patch_providers: Option<&Value>,
) -> Result<Value, CoreError> {
    let mut merged = Map::new();
    merged.insert("schemaVersion".to_owned(), defaults::schema_version_value());
    merged.insert(
        "app".to_owned(),
        merge_app(current.get("app").unwrap_or(&Value::Null), patch_app),
    );
    merged.insert(
        "providers".to_owned(),
        Value::Object(merge_providers(
            current.get("providers").unwrap_or(&Value::Null),
            patch_providers,
        )?),
    );
    Ok(Value::Object(merged))
}

fn merge_app(current: &Value, patch: Option<&Value>) -> Value {
    let mut merged = Map::new();
    if let Value::Object(map) = current {
        merged.extend(map.clone());
    }
    spread_into(&mut merged, patch);
    Value::Object(js_key_order(merged))
}

fn spread_into(target: &mut Map<String, Value>, source: Option<&Value>) {
    match source {
        Some(Value::Object(map)) => {
            for (key, value) in map {
                target.insert(key.clone(), value.clone());
            }
        }
        Some(Value::Array(items)) => {
            for (index, item) in items.iter().enumerate() {
                target.insert(index.to_string(), item.clone());
            }
        }
        Some(Value::String(text)) => {
            for (index, unit) in text.encode_utf16().enumerate() {
                let value = char::from_u32(u32::from(unit)).map_or_else(
                    || Value::String("\u{FFFD}".to_owned()),
                    |ch| Value::String(ch.to_string()),
                );
                target.insert(index.to_string(), value);
            }
        }
        _ => {}
    }
}

fn js_key_order(map: Map<String, Value>) -> Map<String, Value> {
    let numeric = numeric_keys(&map);
    if numeric.is_empty() {
        return map;
    }
    let mut ordered = Map::new();
    for key in numeric {
        ordered.insert(key.clone(), map[&key].clone());
    }
    for (key, value) in map {
        if js_array_index(&key).is_none() {
            ordered.insert(key, value);
        }
    }
    ordered
}

fn numeric_keys(map: &Map<String, Value>) -> Vec<String> {
    let mut keys: Vec<(u32, String)> = map
        .keys()
        .filter_map(|key| js_array_index(key).map(|value| (value, key.clone())))
        .collect();
    keys.sort_unstable_by_key(|(value, _)| *value);
    keys.into_iter().map(|(_, key)| key).collect()
}

fn js_array_index(key: &str) -> Option<u32> {
    if key.is_empty() || !key.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    if key.len() > 1 && key.starts_with('0') {
        return None;
    }
    let value: u32 = key.parse().ok()?;
    (value < 4_294_967_294).then_some(value)
}

fn merge_providers(
    current: &Value,
    patch: Option<&Value>,
) -> Result<Map<String, Value>, CoreError> {
    let mut providers = Map::new();
    for descriptor in slices::registry() {
        let current_slice = match current {
            Value::Object(map) => map.get(descriptor.id),
            _ => None,
        };
        let patch_slice = patch.and_then(|value| value.get(descriptor.id));
        providers.insert(
            descriptor.id.to_owned(),
            validate_provider_slice(descriptor, current_slice, patch_slice)?,
        );
    }
    Ok(providers)
}

fn validate_provider_slice(
    descriptor: &SliceDescriptor,
    current_slice: Option<&Value>,
    patch_slice: Option<&Value>,
) -> Result<Value, CoreError> {
    let basis = match current_slice {
        Some(value) if !value.is_null() => value.clone(),
        _ => (descriptor.defaults)(),
    };
    let Some(patch) = patch_slice else {
        return Ok(parse_slice_or_defaults(descriptor, &basis));
    };
    let merged = match (basis.as_object(), patch.as_object()) {
        (Some(basis_map), Some(patch_map)) => {
            let mut map = basis_map.clone();
            for (key, value) in patch_map {
                map.insert(key.clone(), value.clone());
            }
            Value::Object(map)
        }
        _ => patch.clone(),
    };
    let mut issues = Vec::new();
    match (descriptor.validate)(&merged, &mut issues) {
        Some(parsed) => Ok(parsed),
        None => Err(provider_patch_error(descriptor.id, &issues)),
    }
}

fn parse_slice_or_defaults(descriptor: &SliceDescriptor, value: &Value) -> Value {
    let mut issues = Vec::new();
    match (descriptor.validate)(value, &mut issues) {
        Some(parsed) => parsed,
        None => (descriptor.defaults)(),
    }
}

fn provider_patch_error(id: &str, issues: &[ZodIssue]) -> CoreError {
    let tail = issues
        .first()
        .map_or_else(|| "unknown".to_owned(), |issue| issue.message.clone());
    let app_text = format!("Invalid settings patch for provider \"{id}\": ");
    let message = format!("{app_text}{tail}");
    CoreError::Unknown(ErrorParts::with_detail("Error", &message, &app_text, &tail))
}

pub(crate) fn update_error(path_label: &str, tail: &str) -> CoreError {
    let app_text = format!("Invalid settings update at app.{path_label}: ");
    let message = format!("{app_text}{tail}");
    CoreError::Unknown(ErrorParts::with_detail("Error", &message, &app_text, tail))
}

pub(crate) fn app_update_error(issues: &[ZodIssue]) -> CoreError {
    if let Some(issue) = issues.first() {
        return update_error(&issue.path_label(), &issue.message);
    }
    let message = "Invalid settings update at app.unknown: undefined".to_owned();
    CoreError::Unknown(ErrorParts::app("Error", &message))
}

pub(crate) fn fs_error(err: &std::io::Error) -> CoreError {
    let message = err.to_string();
    CoreError::Unknown(ErrorParts::with_detail("Error", &message, "", &message))
}

#[cfg(test)]
mod tests {
    use super::{app_update_error, merge_settings_file, provider_patch_error};
    use crate::error::CoreError;
    use crate::settings::defaults::default_settings_file;
    use serde_json::{Value, json};

    #[test]
    fn app_merge_keeps_known_order_and_appends_unknown_keys() {
        let merged = merge_settings_file(
            &default_settings_file(),
            Some(&json!({"zzExtra": 1, "theme": "dark"})),
            None,
        )
        .expect("merged");
        let app = merged["app"].as_object().expect("object");
        let keys: Vec<&str> = app.keys().map(String::as_str).collect();
        assert_eq!(keys[0], "launchAtStartup");
        assert_eq!(keys[1], "theme");
        assert_eq!(app["theme"], json!("dark"));
        assert_eq!(*keys.last().expect("key"), "zzExtra");
        assert_eq!(app["zzExtra"], json!(1));
    }

    #[test]
    fn string_patch_spreads_indexed_keys_first() {
        let merged = merge_settings_file(&default_settings_file(), Some(&json!("ab")), None)
            .expect("merged");
        let app = merged["app"].as_object().expect("object");
        let keys: Vec<&str> = app.keys().map(String::as_str).collect();
        assert_eq!(keys[0], "0");
        assert_eq!(keys[1], "1");
        assert_eq!(app["0"], json!("a"));
        assert_eq!(app["1"], json!("b"));
        assert_eq!(keys[2], "launchAtStartup");
    }

    #[test]
    fn null_and_scalar_patches_add_nothing() {
        for patch in [json!(null), json!(42), json!(true), json!([]), Value::Null] {
            let merged =
                merge_settings_file(&default_settings_file(), Some(&patch), None).expect("merged");
            assert_eq!(merged["app"], default_settings_file()["app"]);
        }
        let merged = merge_settings_file(&default_settings_file(), None, Some(&Value::Null))
            .expect("providers null behaves like absent");
        assert_eq!(merged["providers"], default_settings_file()["providers"]);
    }

    #[test]
    fn providers_rebuild_in_registry_order_and_drop_unknown_ids() {
        let merged = merge_settings_file(
            &default_settings_file(),
            None,
            Some(&json!({"bogus": {"a": 1}, "libretranslate": {"endpoint": "https://x.example"}})),
        )
        .expect("merged");
        let providers = merged["providers"].as_object().expect("object");
        let keys: Vec<&str> = providers.keys().map(String::as_str).collect();
        assert_eq!(keys, ["google", "libretranslate"]);
        assert_eq!(
            providers["libretranslate"]["endpoint"],
            json!("https://x.example")
        );
        assert_eq!(providers["libretranslate"]["enabled"], json!(false));
    }

    #[test]
    fn provider_null_patch_throws_like_js_null_is_not_undefined() {
        let error = merge_settings_file(
            &default_settings_file(),
            None,
            Some(&json!({"google": null})),
        )
        .expect_err("null patch slice is present and not plain");
        let CoreError::Unknown(parts) = &error else {
            panic!("unknown expected");
        };
        assert_eq!(
            parts.app_text,
            "Invalid settings patch for provider \"google\": "
        );
        assert_eq!(error.category_id(), "unknown");
    }

    #[test]
    fn error_part_templates_are_verbatim() {
        let issue = crate::settings::zod::ZodIssue {
            path: vec!["debounceMs".to_owned()],
            message: "Too big: expected number to be <=5000".to_owned(),
        };
        let CoreError::Unknown(parts) = app_update_error(&[issue]) else {
            panic!("unknown expected");
        };
        assert_eq!(
            parts.app_text,
            "Invalid settings update at app.debounceMs: "
        );
        assert_eq!(
            parts.message,
            "Invalid settings update at app.debounceMs: Too big: expected number to be <=5000"
        );
        assert_eq!(
            parts.detail.as_deref(),
            Some("Too big: expected number to be <=5000")
        );
        let CoreError::Unknown(parts) = provider_patch_error("google", &[]) else {
            panic!("unknown expected");
        };
        assert_eq!(
            parts.message,
            "Invalid settings patch for provider \"google\": unknown"
        );
        assert_eq!(parts.detail.as_deref(), Some("unknown"));
    }
}
