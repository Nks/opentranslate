use serde_json::{Map, Value};

use crate::settings::defaults::schema_version_value;

pub(crate) fn migrate(raw: &Value) -> Value {
    match raw {
        Value::Object(map) => {
            let mut next = map.clone();
            if !next.contains_key("schemaVersion") {
                next.insert("schemaVersion".to_owned(), schema_version_value());
            }
            if let Some(app @ Value::Object(_)) = next.get("app").cloned() {
                next.insert("app".to_owned(), migrate_app(&app));
            }
            Value::Object(next)
        }
        Value::Array(items) => {
            let mut next: Map<String, Value> = Map::new();
            for (index, item) in items.iter().enumerate() {
                next.insert(index.to_string(), item.clone());
            }
            next.insert("schemaVersion".to_owned(), schema_version_value());
            Value::Object(next)
        }
        other => other.clone(),
    }
}

fn migrate_app(app: &Value) -> Value {
    let Value::Object(map) = app else {
        return app.clone();
    };
    let mut next = map.clone();
    if let Some(Value::String(raw)) = next.get("activeProvider") {
        let structured = serde_json::json!({
            "providerId": raw,
            "sourceSelection": { "mode": "auto" },
            "targetLanguage": null
        });
        next.insert("activeProvider".to_owned(), structured);
    }
    if !next.contains_key("showTray") {
        next.insert("showTray".to_owned(), serde_json::json!(true));
    }
    if !next.contains_key("closeBehavior") {
        next.insert("closeBehavior".to_owned(), serde_json::json!("ask"));
    }
    if !next.contains_key("targetHistory") {
        next.insert("targetHistory".to_owned(), serde_json::json!([]));
    }
    Value::Object(next)
}

#[cfg(test)]
mod tests {
    use super::migrate;
    use crate::settings::defaults::CURRENT_SCHEMA_VERSION;
    use serde_json::{Value, json};

    #[test]
    fn migrate_injects_schema_version_and_backfills_app_defaults() {
        let migrated = migrate(&json!({
            "app": {"launchAtStartup": false, "activeProvider": "google"}
        }));
        assert_eq!(migrated["schemaVersion"], json!(1));
        assert_eq!(
            migrated["app"]["activeProvider"]["providerId"],
            json!("google")
        );
        assert_eq!(
            migrated["app"]["activeProvider"]["sourceSelection"],
            json!({"mode": "auto"})
        );
        assert_eq!(
            migrated["app"]["activeProvider"]["targetLanguage"],
            json!(null)
        );
        assert_eq!(migrated["app"]["showTray"], json!(true));
        assert_eq!(migrated["app"]["closeBehavior"], json!("ask"));
        assert_eq!(migrated["app"]["targetHistory"], json!([]));
    }

    #[test]
    fn migrate_is_conservative_about_primitives_and_partial_objects() {
        let null_version = migrate(&json!({"schemaVersion": null, "app": {}}));
        assert!(null_version["schemaVersion"].is_null());
        for primitive in [json!(null), json!(5), json!("x"), json!(true)] {
            assert_eq!(migrate(&primitive), primitive);
        }
        let partial = migrate(&json!({"app": {"activeProvider": {"providerId": "google"}}}));
        assert_eq!(
            partial["app"]["activeProvider"],
            json!({"providerId": "google"})
        );
    }

    #[test]
    fn migrate_turns_arrays_into_indexed_objects() {
        let migrated = migrate(&json!(["a", "b"]));
        let Value::Object(map) = &migrated else {
            panic!("object expected");
        };
        assert_eq!(map["0"], json!("a"));
        assert_eq!(map["1"], json!("b"));
        assert_eq!(map["schemaVersion"], json!(CURRENT_SCHEMA_VERSION));
    }
}
