use serde_json::{Map, Value};

pub(crate) const SETTINGS_FILE_NAME: &str = "settings.json";
pub(crate) const CURRENT_SCHEMA_VERSION: u64 = 1;
const DEFAULT_QUICK_TRANSLATE_ACCELERATOR: &str = "CommandOrControl+C+C";

pub(crate) fn schema_version_value() -> Value {
    Value::from(CURRENT_SCHEMA_VERSION)
}

pub(crate) fn default_app_settings() -> Value {
    serde_json::json!({
        "launchAtStartup": false,
        "theme": "system",
        "defaultTargetLanguage": null,
        "debounceMs": 350,
        "historyEnabled": true,
        "historyRetentionMode": "forever",
        "showTray": true,
        "closeBehavior": "ask",
        "shortcuts": {
            "quickTranslate": DEFAULT_QUICK_TRANSLATE_ACCELERATOR,
            "openMain": "CommandOrControl+Shift+T",
            "quickTranslateEnabled": true
        },
        "advanced": {
            "requestTimeoutMs": 15000
        },
        "activeProvider": {
            "providerId": null,
            "sourceSelection": {
                "mode": "auto"
            },
            "targetLanguage": null
        },
        "targetHistory": []
    })
}

pub(crate) fn default_google_settings() -> Value {
    serde_json::json!({
        "enabled": false,
        "authMode": "service-account",
        "projectId": "",
        "credentialsJsonPath": "",
        "apiKey": null,
        "edition": "basic",
        "location": null,
        "requestTimeoutMs": 15000
    })
}

pub(crate) fn default_libretranslate_settings() -> Value {
    serde_json::json!({
        "enabled": false,
        "endpoint": "https://libretranslate.com",
        "apiKey": null,
        "requestTimeoutMs": 15000,
        "allowSelfSignedTls": false
    })
}

pub(crate) fn default_provider_map() -> Map<String, Value> {
    let mut providers = Map::new();
    for descriptor in crate::settings::slices::registry() {
        providers.insert(descriptor.id.to_owned(), (descriptor.defaults)());
    }
    providers
}

pub(crate) fn default_settings_file() -> Value {
    let mut file = Map::new();
    file.insert("schemaVersion".to_owned(), schema_version_value());
    file.insert("app".to_owned(), default_app_settings());
    file.insert(
        "providers".to_owned(),
        Value::Object(default_provider_map()),
    );
    Value::Object(file)
}

#[cfg(test)]
mod tests {
    use super::{default_app_settings, default_settings_file};
    use crate::settings::accelerator::SettingsPlatform;
    use crate::settings::schema::{validate_app_value, validate_settings_file};
    use crate::types::js_json::to_js_json_indented;

    #[test]
    fn default_app_passes_its_own_schema_in_schema_order() {
        let mut issues = Vec::new();
        let parsed = validate_app_value(
            &default_app_settings(),
            &[],
            &mut issues,
            SettingsPlatform::Linux,
        )
        .expect("valid");
        assert_eq!(issues, Vec::new());
        let keys: Vec<&str> = parsed
            .as_object()
            .expect("object")
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(
            keys,
            [
                "launchAtStartup",
                "theme",
                "defaultTargetLanguage",
                "debounceMs",
                "historyEnabled",
                "historyRetentionMode",
                "showTray",
                "closeBehavior",
                "shortcuts",
                "advanced",
                "activeProvider",
                "targetHistory"
            ]
        );
    }

    #[test]
    fn default_file_bytes_match_inventory_json() {
        let mut issues = Vec::new();
        let valid = validate_settings_file(
            &default_settings_file(),
            &mut issues,
            SettingsPlatform::Linux,
        );
        assert!(valid.is_some());
        let text = to_js_json_indented(&default_settings_file(), 2);
        assert!(text.starts_with(
            "{\n  \"schemaVersion\": 1,\n  \"app\": {\n    \"launchAtStartup\": false,"
        ));
        assert!(text.contains("\"quickTranslate\": \"CommandOrControl+C+C\","));
        assert!(text.contains("\"endpoint\": \"https://libretranslate.com\","));
        assert!(!text.ends_with('\n'));
        let round: serde_json::Value = serde_json::from_str(&text).expect("parses");
        assert_eq!(round, default_settings_file());
    }
}
