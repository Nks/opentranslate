use serde_json::{Map, Value};

use crate::settings::accelerator::SettingsPlatform;
use crate::settings::fields::{
    validate_active_provider, validate_advanced, validate_shortcuts, validate_target_history,
};
use crate::settings::req::{
    push_issue, req_bool, req_debounce_ms, req_enum, req_nullable_string_min_one,
    req_number_int_positive, undefined_issue,
};
use crate::settings::zod::{ZodIssue, invalid_type};

const THEME_OPTIONS: [&str; 3] = ["system", "light", "dark"];
const RETENTION_OPTIONS: [&str; 3] = ["forever", "last-30-days", "last-100-entries"];
const CLOSE_BEHAVIOR_OPTIONS: [&str; 3] = ["ask", "hide", "quit"];

pub(crate) struct ValidatedFile {
    pub app: Value,
    pub providers: Map<String, Value>,
}

pub(crate) fn validate_app_value(
    value: &Value,
    path: &[String],
    issues: &mut Vec<ZodIssue>,
    platform: SettingsPlatform,
) -> Option<Value> {
    let Value::Object(map) = value else {
        push_issue(issues, path, invalid_type("object", value));
        return None;
    };
    let before = issues.len();
    let mut out = Map::new();
    out.insert(
        "launchAtStartup".to_owned(),
        req_bool(map, "launchAtStartup", path, issues).unwrap_or(Value::Null),
    );
    out.insert(
        "theme".to_owned(),
        req_enum(map, "theme", &THEME_OPTIONS, path, issues).unwrap_or(Value::Null),
    );
    out.insert(
        "defaultTargetLanguage".to_owned(),
        req_nullable_string_min_one(map, "defaultTargetLanguage", path, issues)
            .unwrap_or(Value::Null),
    );
    out.insert(
        "debounceMs".to_owned(),
        req_debounce_ms(map, "debounceMs", path, issues).unwrap_or(Value::Null),
    );
    out.insert(
        "historyEnabled".to_owned(),
        req_bool(map, "historyEnabled", path, issues).unwrap_or(Value::Null),
    );
    out.insert(
        "historyRetentionMode".to_owned(),
        req_enum(
            map,
            "historyRetentionMode",
            &RETENTION_OPTIONS,
            path,
            issues,
        )
        .unwrap_or(Value::Null),
    );
    out.insert(
        "showTray".to_owned(),
        req_bool(map, "showTray", path, issues).unwrap_or(Value::Null),
    );
    out.insert(
        "closeBehavior".to_owned(),
        req_enum(map, "closeBehavior", &CLOSE_BEHAVIOR_OPTIONS, path, issues)
            .unwrap_or(Value::Null),
    );
    out.insert(
        "shortcuts".to_owned(),
        validate_shortcuts(map, path, issues, platform).unwrap_or(Value::Null),
    );
    out.insert(
        "advanced".to_owned(),
        validate_advanced(map, path, issues).unwrap_or(Value::Null),
    );
    out.insert(
        "activeProvider".to_owned(),
        validate_active_provider(map, path, issues).unwrap_or(Value::Null),
    );
    out.insert(
        "targetHistory".to_owned(),
        validate_target_history(map, path, issues).unwrap_or(Value::Null),
    );
    if issues.len() != before {
        return None;
    }
    Some(Value::Object(out))
}

pub(crate) fn validate_settings_file(
    value: &Value,
    issues: &mut Vec<ZodIssue>,
    platform: SettingsPlatform,
) -> Option<ValidatedFile> {
    let Value::Object(root) = value else {
        push_issue(issues, &[], invalid_type("object", value));
        return None;
    };
    let before = issues.len();
    req_number_int_positive(root, "schemaVersion", &[], issues);
    let app_path = vec!["app".to_owned()];
    let app_value = match root.get("app") {
        None => {
            push_issue(issues, &app_path, undefined_issue("object"));
            None
        }
        Some(inner) => validate_app_value(inner, &app_path, issues, platform),
    };
    let providers_path = vec!["providers".to_owned()];
    let providers = match root.get("providers") {
        None => {
            push_issue(issues, &providers_path, undefined_issue("record"));
            Map::new()
        }
        Some(Value::Object(map)) => map.clone(),
        Some(other) => {
            push_issue(issues, &providers_path, invalid_type("record", other));
            Map::new()
        }
    };
    if issues.len() != before {
        return None;
    }
    Some(ValidatedFile {
        app: app_value.unwrap_or(Value::Null),
        providers,
    })
}

#[cfg(test)]
mod tests {
    use super::validate_app_value;
    use crate::settings::accelerator::SettingsPlatform;
    use serde_json::{Value, json};

    fn first_failure(app: &Value) -> (String, String) {
        let mut issues = Vec::new();
        assert!(validate_app_value(app, &[], &mut issues, SettingsPlatform::Linux).is_none());
        let issue = issues.first().expect("issue");
        (issue.path.join("."), issue.message.clone())
    }

    fn base_app() -> Value {
        crate::settings::defaults::default_app_settings()
    }

    #[test]
    fn first_issue_paths_and_messages_match_zod() {
        assert_eq!(
            first_failure(&json!({})),
            (
                "launchAtStartup".to_owned(),
                "Invalid input: expected boolean, received undefined".to_owned()
            )
        );
        let mut null_theme = base_app();
        null_theme["theme"] = json!(null);
        assert_eq!(
            first_failure(&null_theme),
            (
                "theme".to_owned(),
                "Invalid option: expected one of \"system\"|\"light\"|\"dark\"".to_owned()
            )
        );
        let mut missing_theme = base_app();
        missing_theme.as_object_mut().expect("map").remove("theme");
        assert_eq!(
            first_failure(&missing_theme),
            (
                "theme".to_owned(),
                "Invalid option: expected one of \"system\"|\"light\"|\"dark\"".to_owned()
            )
        );
        let mut over = base_app();
        over["debounceMs"] = json!(5001);
        assert_eq!(
            first_failure(&over),
            (
                "debounceMs".to_owned(),
                "Too big: expected number to be <=5000".to_owned()
            )
        );
        let mut float = base_app();
        float["debounceMs"] = json!(-1.5);
        assert_eq!(
            first_failure(&float),
            (
                "debounceMs".to_owned(),
                "Invalid input: expected int, received number".to_owned()
            )
        );
        let mut empty_target = base_app();
        empty_target["defaultTargetLanguage"] = json!("");
        assert_eq!(
            first_failure(&empty_target),
            (
                "defaultTargetLanguage".to_owned(),
                "Too small: expected string to have >=1 characters".to_owned()
            )
        );
    }

    #[test]
    fn nested_paths_are_dotted() {
        let mut partial = base_app();
        partial["shortcuts"] = json!({"quickTranslate": "CommandOrControl+Shift+X"});
        assert_eq!(
            first_failure(&partial),
            (
                "shortcuts.openMain".to_owned(),
                "Invalid input: expected string, received undefined".to_owned()
            )
        );
        let mut bad_accel = base_app();
        bad_accel["shortcuts"]["quickTranslate"] = json!("C");
        assert_eq!(
            first_failure(&bad_accel),
            (
                "shortcuts.quickTranslate".to_owned(),
                "Invalid quick-translate shortcut accelerator".to_owned()
            )
        );
        let mut bad_union = base_app();
        bad_union["activeProvider"]["sourceSelection"] = json!({"mode": "weird"});
        assert_eq!(
            first_failure(&bad_union),
            (
                "activeProvider.sourceSelection.mode".to_owned(),
                "Invalid discriminator value. Expected 'auto' | 'explicit'".to_owned()
            )
        );
        let mut missing_code = base_app();
        missing_code["activeProvider"]["sourceSelection"] = json!({"mode": "explicit"});
        assert_eq!(
            first_failure(&missing_code),
            (
                "activeProvider.sourceSelection.code".to_owned(),
                "Invalid input: expected string, received undefined".to_owned()
            )
        );
        let mut bad_history = base_app();
        bad_history["targetHistory"] = json!(["a", 42]);
        assert_eq!(
            first_failure(&bad_history),
            (
                "targetHistory.1".to_owned(),
                "Invalid input: expected string, received number".to_owned()
            )
        );
    }

    #[test]
    fn valid_app_normalizes_key_order_strips_and_transforms() {
        let mut shuffled = base_app();
        {
            let map = shuffled.as_object_mut().expect("map");
            map.remove("launchAtStartup");
            map.insert("zzTop".to_owned(), json!(1));
            map.insert("launchAtStartup".to_owned(), json!(false));
            map["shortcuts"] = json!({"quickTranslateEnabled": true, "openMain": "Ctrl+T", "quickTranslate": "Ctrl+X+X", "zzSub": 2});
            map["targetHistory"] = json!(["a", "b", "a", "c", "d", "e", "f"]);
            map["activeProvider"] = json!({"targetLanguage": "fr", "sourceSelection": {"mode": "auto", "extra": 9}, "providerId": "google"});
        }
        let mut issues = Vec::new();
        let parsed = validate_app_value(&shuffled, &[], &mut issues, SettingsPlatform::Linux)
            .expect("valid");
        assert_eq!(issues, Vec::new());
        assert!(parsed.get("zzTop").is_none());
        assert_eq!(
            parsed["shortcuts"],
            json!({"quickTranslate": "Ctrl+X+X", "openMain": "Ctrl+T", "quickTranslateEnabled": true})
        );
        assert_eq!(parsed["targetHistory"], json!(["a", "b", "c", "d", "e"]));
        assert_eq!(
            parsed["activeProvider"],
            json!({"providerId": "google", "sourceSelection": {"mode": "auto"}, "targetLanguage": "fr"})
        );
    }
}
