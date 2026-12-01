use serde_json::{Map, Value};

use crate::settings::defaults;
use crate::settings::req::{
    req_bool, req_enum, req_nullable_string_any, req_nullable_string_min_one,
    req_number_int_positive, req_string_any,
};
use crate::settings::url::endpoint_url_value;
use crate::settings::zod::{ZodIssue, invalid_type};

const GOOGLE_AUTH_MODES: [&str; 2] = ["service-account", "api-key"];
const GOOGLE_EDITIONS: [&str; 2] = ["basic", "advanced"];
pub(crate) const LIBRE_ENDPOINT_REFINE_MESSAGE: &str = "endpoint must use http or https";

pub(crate) struct SliceDescriptor {
    pub id: &'static str,
    pub defaults: fn() -> Value,
    pub validate: fn(&Value, &mut Vec<ZodIssue>) -> Option<Value>,
}

pub(crate) fn registry() -> &'static [SliceDescriptor] {
    &SHIPPED
}

const SHIPPED: [SliceDescriptor; 2] = [
    SliceDescriptor {
        id: "google",
        defaults: defaults::default_google_settings,
        validate: validate_google_slice,
    },
    SliceDescriptor {
        id: "libretranslate",
        defaults: defaults::default_libretranslate_settings,
        validate: validate_libre_slice,
    },
];

fn as_slice_object<'a>(
    value: &'a Value,
    issues: &mut Vec<ZodIssue>,
) -> Option<&'a Map<String, Value>> {
    match value {
        Value::Object(map) => Some(map),
        other => {
            ZodIssue::push(issues, &[], invalid_type("object", other));
            None
        }
    }
}

fn validate_google_slice(value: &Value, issues: &mut Vec<ZodIssue>) -> Option<Value> {
    let map = as_slice_object(value, issues)?;
    let before = issues.len();
    let mut out = Map::new();
    out.insert(
        "enabled".to_owned(),
        req_bool(map, "enabled", &[], issues).unwrap_or(Value::Null),
    );
    out.insert(
        "authMode".to_owned(),
        req_enum(map, "authMode", &GOOGLE_AUTH_MODES, &[], issues).unwrap_or(Value::Null),
    );
    out.insert(
        "projectId".to_owned(),
        req_string_any(map, "projectId", &[], issues).unwrap_or(Value::Null),
    );
    out.insert(
        "credentialsJsonPath".to_owned(),
        req_string_any(map, "credentialsJsonPath", &[], issues).unwrap_or(Value::Null),
    );
    out.insert(
        "apiKey".to_owned(),
        req_nullable_string_min_one(map, "apiKey", &[], issues).unwrap_or(Value::Null),
    );
    out.insert(
        "edition".to_owned(),
        req_enum(map, "edition", &GOOGLE_EDITIONS, &[], issues).unwrap_or(Value::Null),
    );
    out.insert(
        "location".to_owned(),
        req_nullable_string_any(map, "location", &[], issues).unwrap_or(Value::Null),
    );
    out.insert(
        "requestTimeoutMs".to_owned(),
        req_number_int_positive(map, "requestTimeoutMs", &[], issues).unwrap_or(Value::Null),
    );
    if issues.len() != before {
        return None;
    }
    Some(Value::Object(out))
}

fn validate_libre_slice(value: &Value, issues: &mut Vec<ZodIssue>) -> Option<Value> {
    let map = as_slice_object(value, issues)?;
    let before = issues.len();
    let mut out = Map::new();
    out.insert(
        "enabled".to_owned(),
        req_bool(map, "enabled", &[], issues).unwrap_or(Value::Null),
    );
    out.insert("endpoint".to_owned(), endpoint_field(map, issues));
    out.insert(
        "apiKey".to_owned(),
        req_nullable_string_min_one(map, "apiKey", &[], issues).unwrap_or(Value::Null),
    );
    out.insert(
        "requestTimeoutMs".to_owned(),
        req_number_int_positive(map, "requestTimeoutMs", &[], issues).unwrap_or(Value::Null),
    );
    out.insert(
        "allowSelfSignedTls".to_owned(),
        req_bool(map, "allowSelfSignedTls", &[], issues).unwrap_or(Value::Null),
    );
    if issues.len() != before {
        return None;
    }
    Some(Value::Object(out))
}

fn endpoint_field(map: &Map<String, Value>, issues: &mut Vec<ZodIssue>) -> Value {
    let path = ["endpoint".to_owned()];
    let text = match map.get("endpoint") {
        None => {
            ZodIssue::push(
                issues,
                &path,
                "Invalid input: expected string, received undefined".to_owned(),
            );
            return Value::Null;
        }
        Some(Value::String(text)) => text.clone(),
        Some(other) => {
            ZodIssue::push(issues, &path, invalid_type("string", other));
            return Value::Null;
        }
    };
    let checked = endpoint_url_value(&text);
    if checked.is_none() {
        ZodIssue::push(issues, &path, "Invalid URL".to_owned());
    }
    let checked_text = checked.clone().unwrap_or_else(|| text.clone());
    if !checked_text.starts_with("http://") && !checked_text.starts_with("https://") {
        ZodIssue::push(issues, &path, LIBRE_ENDPOINT_REFINE_MESSAGE.to_owned());
    }
    checked.map_or_else(|| Value::String(text), Value::String)
}

#[cfg(test)]
mod tests {
    use super::{LIBRE_ENDPOINT_REFINE_MESSAGE, registry};
    use crate::settings::defaults;
    use crate::settings::zod::js_type_name;
    use serde_json::json;

    #[test]
    fn registry_order_and_defaults_round_trip() {
        let ids: Vec<&str> = registry().iter().map(|descriptor| descriptor.id).collect();
        assert_eq!(ids, ["google", "libretranslate"]);
        let mut issues = Vec::new();
        for descriptor in registry() {
            let defaults = (descriptor.defaults)();
            assert!((descriptor.validate)(&defaults, &mut issues).is_some());
        }
        assert_eq!(issues, Vec::new());
    }

    #[test]
    fn defaults_have_schema_key_order() {
        let google = defaults::default_google_settings();
        let keys: Vec<&str> = google
            .as_object()
            .expect("object")
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(
            keys,
            [
                "enabled",
                "authMode",
                "projectId",
                "credentialsJsonPath",
                "apiKey",
                "edition",
                "location",
                "requestTimeoutMs"
            ]
        );
        let libre = defaults::default_libretranslate_settings();
        let keys: Vec<&str> = libre
            .as_object()
            .expect("object")
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(
            keys,
            [
                "enabled",
                "endpoint",
                "apiKey",
                "requestTimeoutMs",
                "allowSelfSignedTls"
            ]
        );
    }

    #[test]
    fn google_slice_strips_unknown_and_reorders() {
        let mut issues = Vec::new();
        let parsed = (registry()[0].validate)(
            &json!({"requestTimeoutMs": 15000, "zz": 1, "location": null, "enabled": true, "authMode": "api-key", "projectId": "", "credentialsJsonPath": "", "apiKey": "k", "edition": "basic"}),
            &mut issues,
        )
        .expect("valid");
        assert_eq!(issues, Vec::new());
        assert!(parsed.get("zz").is_none());
        let keys: Vec<&str> = parsed
            .as_object()
            .expect("object")
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(&keys[..2], ["enabled", "authMode"]);
    }

    #[test]
    fn google_slice_first_issue_is_declaration_order() {
        let mut issues = Vec::new();
        assert!((registry()[0].validate)(&json!({"enabled": "x"}), &mut issues).is_none());
        assert_eq!(
            issues[0].message,
            "Invalid input: expected boolean, received string"
        );
        let mut issues = Vec::new();
        assert!((registry()[0].validate)(&json!({}), &mut issues).is_none());
        assert_eq!(
            issues[0].message,
            "Invalid input: expected boolean, received undefined"
        );
        let mut slice = defaults::default_google_settings();
        slice["apiKey"] = json!("");
        let mut issues = Vec::new();
        assert!((registry()[0].validate)(&slice, &mut issues).is_none());
        assert_eq!(
            issues[0].message,
            "Too small: expected string to have >=1 characters"
        );
    }

    #[test]
    fn libre_endpoint_refine_messages() {
        let mut issues = Vec::new();
        assert!((registry()[1].validate)(
            &json!({"enabled": false, "endpoint": "ftp://nope.example", "apiKey": null, "requestTimeoutMs": 15000, "allowSelfSignedTls": false}),
            &mut issues
        )
        .is_none());
        assert_eq!(issues[0].message, LIBRE_ENDPOINT_REFINE_MESSAGE);
        let mut issues = Vec::new();
        assert!((registry()[1].validate)(
            &json!({"enabled": false, "endpoint": "not a url", "apiKey": null, "requestTimeoutMs": 15000, "allowSelfSignedTls": false}),
            &mut issues
        )
        .is_none());
        assert_eq!(issues[0].message, "Invalid URL");
        assert_eq!(issues[1].message, LIBRE_ENDPOINT_REFINE_MESSAGE);
    }

    #[test]
    fn libre_endpoint_accepts_https_and_stores_trimmed_value() {
        let mut issues = Vec::new();
        let parsed = (registry()[1].validate)(
            &json!({"enabled": false, "endpoint": " https://x.example\n", "apiKey": null, "requestTimeoutMs": 15000, "allowSelfSignedTls": false}),
            &mut issues,
        )
        .expect("valid");
        assert_eq!(parsed["endpoint"], json!("https://x.example"));
    }

    #[test]
    fn slice_non_object_root_reports_object_issue() {
        for (index, parsed) in [(0, json!("x")), (1, json!(null)), (1, json!([1]))] {
            let mut issues = Vec::new();
            assert!((registry()[index].validate)(&parsed, &mut issues).is_none());
            assert_eq!(
                issues[0].message,
                format!(
                    "Invalid input: expected object, received {}",
                    js_type_name(&parsed)
                )
            );
        }
    }
}
