use serde_json::{Map, Value};

use crate::settings::accelerator::{SettingsPlatform, validate_quick_translate_shortcut};
use crate::settings::req::{
    push_issue, req_bool, req_nullable_string_min_one, req_number_int_positive, req_object,
    undefined_issue,
};
use crate::settings::zod::{
    TOO_SMALL_STRING, ZodIssue, check_string_min_one, invalid_type, sub_path,
};

pub(crate) const TARGET_HISTORY_MAX: usize = 5;
pub(crate) const QUICK_TRANSLATE_REFINE_MESSAGE: &str =
    "Invalid quick-translate shortcut accelerator";

fn check_quick_translate(
    map: &Map<String, Value>,
    name: &str,
    path: &[String],
    issues: &mut Vec<ZodIssue>,
    platform: SettingsPlatform,
) -> Option<String> {
    let key = sub_path(path, name);
    match map.get(name) {
        None => {
            push_issue(issues, &key, undefined_issue("string"));
            None
        }
        Some(Value::String(text)) => {
            if text.is_empty() {
                push_issue(issues, &key, TOO_SMALL_STRING.to_owned());
            }
            if !validate_quick_translate_shortcut(text, platform).is_empty() {
                push_issue(issues, &key, QUICK_TRANSLATE_REFINE_MESSAGE.to_owned());
            }
            Some(text.clone())
        }
        Some(other) => {
            push_issue(issues, &key, invalid_type("string", other));
            None
        }
    }
}

pub(crate) fn validate_shortcuts(
    map: &Map<String, Value>,
    path: &[String],
    issues: &mut Vec<ZodIssue>,
    platform: SettingsPlatform,
) -> Option<Value> {
    let sub = req_object(map, "shortcuts", path, issues)?;
    let key = sub_path(path, "shortcuts");
    let before = issues.len();
    let quick_translate = check_quick_translate(sub, "quickTranslate", &key, issues, platform);
    let open_main = check_string_min_one_field(sub, "openMain", &key, issues);
    let enabled = req_bool(sub, "quickTranslateEnabled", &key, issues);
    if issues.len() != before {
        return None;
    }
    let mut out = Map::new();
    out.insert(
        "quickTranslate".to_owned(),
        Value::String(quick_translate.unwrap_or_default()),
    );
    out.insert(
        "openMain".to_owned(),
        Value::String(open_main.unwrap_or_default()),
    );
    out.insert(
        "quickTranslateEnabled".to_owned(),
        enabled.unwrap_or(Value::Null),
    );
    Some(Value::Object(out))
}

fn check_string_min_one_field(
    map: &Map<String, Value>,
    name: &str,
    path: &[String],
    issues: &mut Vec<ZodIssue>,
) -> Option<String> {
    let key = sub_path(path, name);
    match map.get(name) {
        None => {
            push_issue(issues, &key, undefined_issue("string"));
            None
        }
        Some(value) => check_string_min_one(value, &key, issues),
    }
}

pub(crate) fn validate_advanced(
    map: &Map<String, Value>,
    path: &[String],
    issues: &mut Vec<ZodIssue>,
) -> Option<Value> {
    let sub = req_object(map, "advanced", path, issues)?;
    let key = sub_path(path, "advanced");
    let before = issues.len();
    let timeout = req_number_int_positive(sub, "requestTimeoutMs", &key, issues);
    if issues.len() != before {
        return None;
    }
    let mut out = Map::new();
    out.insert(
        "requestTimeoutMs".to_owned(),
        timeout.unwrap_or(Value::Null),
    );
    Some(Value::Object(out))
}

fn validate_source_selection(
    map: &Map<String, Value>,
    path: &[String],
    issues: &mut Vec<ZodIssue>,
) -> Option<Value> {
    let key = sub_path(path, "sourceSelection");
    let Some(Value::Object(sub)) = map.get("sourceSelection") else {
        let message = match map.get("sourceSelection") {
            None => undefined_issue("object"),
            Some(other) => invalid_type("object", other),
        };
        push_issue(issues, &key, message);
        return None;
    };
    match sub.get("mode") {
        Some(Value::String(mode)) if mode == "auto" => {
            let mut out = Map::new();
            out.insert("mode".to_owned(), Value::String("auto".to_owned()));
            Some(Value::Object(out))
        }
        Some(Value::String(mode)) if mode == "explicit" => {
            let before = issues.len();
            let code = check_string_min_one_field(sub, "code", &key, issues);
            if issues.len() != before {
                return None;
            }
            let mut out = Map::new();
            out.insert("mode".to_owned(), Value::String("explicit".to_owned()));
            out.insert("code".to_owned(), Value::String(code.unwrap_or_default()));
            Some(Value::Object(out))
        }
        _ => {
            push_issue(
                issues,
                &sub_path(&key, "mode"),
                "Invalid discriminator value. Expected 'auto' | 'explicit'".to_owned(),
            );
            None
        }
    }
}

pub(crate) fn validate_active_provider(
    map: &Map<String, Value>,
    path: &[String],
    issues: &mut Vec<ZodIssue>,
) -> Option<Value> {
    let sub = req_object(map, "activeProvider", path, issues)?;
    let key = sub_path(path, "activeProvider");
    let before = issues.len();
    let provider_id = req_nullable_string_min_one(sub, "providerId", &key, issues);
    let source_selection = validate_source_selection(sub, &key, issues);
    let target_language = req_nullable_string_min_one(sub, "targetLanguage", &key, issues);
    if issues.len() != before {
        return None;
    }
    let mut out = Map::new();
    out.insert("providerId".to_owned(), provider_id.unwrap_or(Value::Null));
    out.insert(
        "sourceSelection".to_owned(),
        source_selection.unwrap_or(Value::Null),
    );
    out.insert(
        "targetLanguage".to_owned(),
        target_language.unwrap_or(Value::Null),
    );
    Some(Value::Object(out))
}

pub(crate) fn validate_target_history(
    map: &Map<String, Value>,
    path: &[String],
    issues: &mut Vec<ZodIssue>,
) -> Option<Value> {
    let key = sub_path(path, "targetHistory");
    let items: &[Value] = match map.get("targetHistory") {
        None => {
            push_issue(issues, &key, undefined_issue("array"));
            return None;
        }
        Some(Value::Array(items)) => items,
        Some(other) => {
            push_issue(issues, &key, invalid_type("array", other));
            return None;
        }
    };
    let mut values: Vec<String> = Vec::new();
    let mut failed = false;
    for (index, item) in items.iter().enumerate() {
        let item_path = sub_path(&key, &index.to_string());
        match check_string_min_one(item, &item_path, issues) {
            Some(text) => values.push(text),
            None => failed = true,
        }
    }
    if failed {
        return None;
    }
    let mut deduped: Vec<String> = Vec::new();
    for entry in values {
        if !deduped.contains(&entry) {
            deduped.push(entry);
        }
        if deduped.len() >= TARGET_HISTORY_MAX {
            break;
        }
    }
    Some(Value::Array(
        deduped.into_iter().map(Value::String).collect(),
    ))
}
