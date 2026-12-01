use opentranslate_core::types::providers::{ProviderFieldDependency, ProviderSettingsField};
use serde_json::Value;

#[must_use]
pub fn boolean_value(value: Option<&Value>) -> bool {
    matches!(value, Some(Value::Bool(true)))
}

#[must_use]
pub fn number_value(value: Option<&Value>) -> f64 {
    value.and_then(Value::as_f64).unwrap_or_default()
}

#[must_use]
pub fn depends_on_matches(stored: Option<&Value>, dependency: &ProviderFieldDependency) -> bool {
    stored == Some(&dependency.equals)
}

#[must_use]
pub fn field_visible(
    field: &ProviderSettingsField,
    slice: &serde_json::Map<String, Value>,
) -> bool {
    match &field.depends_on {
        None => true,
        Some(dependency) => depends_on_matches(slice.get(&dependency.key), dependency),
    }
}

#[must_use]
pub fn enum_index(values: &[String], selected: Option<&Value>) -> u32 {
    let current = match selected {
        Some(Value::String(text)) => text.as_str(),
        _ => "",
    };
    values
        .iter()
        .position(|value| value == current)
        .and_then(|index| u32::try_from(index).ok())
        .unwrap_or(0)
}

pub fn set_slice_value(slice: &mut serde_json::Map<String, Value>, key: &str, value: Value) {
    slice.insert(key.to_owned(), value);
}

#[cfg(test)]
mod tests {
    use super::{
        boolean_value, depends_on_matches, enum_index, field_visible, number_value, set_slice_value,
    };
    use opentranslate_core::types::providers::{
        ProviderFieldDependency, ProviderFieldType, ProviderSettingsField,
    };
    use serde_json::{Map, Value, json};

    fn field(key: &str, depends_on: Option<ProviderFieldDependency>) -> ProviderSettingsField {
        ProviderSettingsField {
            key: key.to_owned(),
            label: key.to_owned(),
            description: None,
            placeholder: None,
            r#type: ProviderFieldType::String,
            enum_options: None,
            required: false,
            group: opentranslate_core::types::providers::ProviderFieldGroup::General,
            depends_on,
            validate: None,
        }
    }

    fn slice(pairs: &[(&str, Value)]) -> Map<String, Value> {
        pairs
            .iter()
            .map(|(key, value)| ((*key).to_owned(), value.clone()))
            .collect()
    }

    #[test]
    fn boolean_requires_true() {
        assert!(boolean_value(Some(&json!(true))));
        assert!(!boolean_value(Some(&json!("true"))));
        assert!(!boolean_value(Some(&json!(1))));
        assert!(!boolean_value(None));
    }

    #[test]
    fn number_value_defaults_to_zero_like_number_of_empty() {
        assert_eq!(number_value(Some(&json!(15000))), 15000.0);
        assert_eq!(number_value(Some(&Value::Null)), 0.0);
        assert_eq!(number_value(None), 0.0);
    }

    #[test]
    fn depends_on_requires_strong_equality_of_the_stored_value() {
        let dependency = ProviderFieldDependency {
            key: "authMode".to_owned(),
            equals: json!("service-account"),
        };
        assert!(depends_on_matches(
            Some(&json!("service-account")),
            &dependency
        ));
        assert!(!depends_on_matches(Some(&json!("api-key")), &dependency));
        assert!(!depends_on_matches(None, &dependency));
    }

    #[test]
    fn fields_hide_until_their_dependency_value_matches() {
        let dependency = ProviderFieldDependency {
            key: "authMode".to_owned(),
            equals: json!("service-account"),
        };
        let hidden = field("credentialsJsonPath", Some(dependency));
        let shown = field("projectId", None);
        assert!(!field_visible(
            &hidden,
            &slice(&[("authMode", json!("api-key"))])
        ));
        assert!(field_visible(
            &hidden,
            &slice(&[("authMode", json!("service-account"))])
        ));
        assert!(field_visible(&shown, &Map::new()));
    }

    #[test]
    fn enum_index_falls_back_to_first_like_the_vue_string_coercion() {
        let values = ["basic".to_owned(), "advanced".to_owned()];
        assert_eq!(enum_index(&values, Some(&json!("advanced"))), 1);
        assert_eq!(enum_index(&values, Some(&json!("ghost"))), 0);
        assert_eq!(enum_index(&values, Some(&Value::Null)), 0);
        assert_eq!(enum_index(&values, None), 0);
    }

    #[test]
    fn set_slice_value_replaces_like_a_javascript_spread() {
        let mut current = slice(&[("enabled", json!(false))]);
        set_slice_value(&mut current, "enabled", json!(true));
        assert_eq!(current.get("enabled"), Some(&json!(true)));
    }
}
