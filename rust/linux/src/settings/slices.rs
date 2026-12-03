use opentranslate_core::types::providers::{
    ProviderFieldDependency, ProviderSettingsField, ProviderValue,
};

use super::state::ProviderSlice;

#[must_use]
pub fn boolean_value(slice: &ProviderSlice, key: &str) -> bool {
    matches!(slice.get(key), Some(ProviderValue::Boolean { value: true }))
}

#[must_use]
pub fn number_value(slice: &ProviderSlice, key: &str) -> f64 {
    f64::from(match slice.get(key) {
        Some(ProviderValue::Number { value }) => *value,
        _ => 0,
    })
}

#[must_use]
pub fn stored_text(slice: &ProviderSlice, key: &str) -> String {
    match slice.get(key) {
        Some(ProviderValue::Text { text }) => text.clone(),
        Some(ProviderValue::Number { value }) => value.to_string(),
        _ => String::new(),
    }
}

#[must_use]
pub fn depends_on_matches(
    stored: Option<&ProviderValue>,
    dependency: &ProviderFieldDependency,
) -> bool {
    stored == Some(&dependency.equals)
}

#[must_use]
pub fn field_visible(field: &ProviderSettingsField, slice: &ProviderSlice) -> bool {
    match &field.depends_on {
        None => true,
        Some(dependency) => depends_on_matches(slice.get(&dependency.key), dependency),
    }
}

#[must_use]
pub fn enum_index(values: &[String], selected: Option<&ProviderValue>) -> u32 {
    let current = match selected {
        Some(ProviderValue::Text { text }) => text.as_str(),
        _ => "",
    };
    values
        .iter()
        .position(|value| value == current)
        .and_then(|index| u32::try_from(index).ok())
        .unwrap_or(0)
}

pub fn set_slice_value(slice: &mut ProviderSlice, key: &str, value: ProviderValue) {
    slice.insert(key.to_owned(), value);
}

#[cfg(test)]
mod tests {
    use super::{
        boolean_value, depends_on_matches, enum_index, field_visible, number_value,
        set_slice_value, stored_text,
    };
    use opentranslate_core::types::providers::{
        ProviderFieldDependency, ProviderFieldGroup, ProviderFieldType, ProviderSettingsField,
        ProviderValue,
    };
    use opentranslate_core::types::settings::{GoogleAuthMode, GoogleEdition};

    fn slice(pairs: &[(&str, ProviderValue)]) -> super::ProviderSlice {
        pairs
            .iter()
            .map(|(key, value)| ((*key).to_owned(), value.clone()))
            .collect()
    }

    fn field(key: &str, depends_on: Option<ProviderFieldDependency>) -> ProviderSettingsField {
        ProviderSettingsField {
            key: key.to_owned(),
            label: key.to_owned(),
            description: None,
            placeholder: None,
            r#type: ProviderFieldType::String,
            enum_options: None,
            required: false,
            group: ProviderFieldGroup::General,
            depends_on,
            validate: None,
        }
    }

    #[test]
    fn boolean_requires_true() {
        let on = slice(&[("enabled", ProviderValue::from(true))]);
        let text = slice(&[("enabled", ProviderValue::text("true"))]);
        let number = slice(&[("enabled", ProviderValue::from(1_u32))]);
        assert!(boolean_value(&on, "enabled"));
        assert!(!boolean_value(&text, "enabled"));
        assert!(!boolean_value(&number, "enabled"));
        assert!(!boolean_value(&slice(&[]), "enabled"));
    }

    #[test]
    fn number_value_defaults_to_zero_like_number_of_empty() {
        let full = slice(&[("requestTimeoutMs", ProviderValue::from(15_000_u32))]);
        assert_eq!(number_value(&full, "requestTimeoutMs"), 15_000.0);
        assert_eq!(number_value(&slice(&[]), "requestTimeoutMs"), 0.0);
    }

    #[test]
    fn stored_text_reads_text_and_number_values() {
        let text = slice(&[("projectId", ProviderValue::text("demo"))]);
        assert_eq!(stored_text(&text, "projectId"), "demo");
        let number = slice(&[("requestTimeoutMs", ProviderValue::from(5_u32))]);
        assert_eq!(stored_text(&number, "requestTimeoutMs"), "5");
        assert_eq!(stored_text(&slice(&[]), "projectId"), "");
    }

    #[test]
    fn depends_on_requires_equality_of_the_stored_value() {
        let dependency = ProviderFieldDependency {
            key: "authMode".to_owned(),
            equals: ProviderValue::text(GoogleAuthMode::ServiceAccount.as_str()),
        };
        assert!(depends_on_matches(
            Some(&ProviderValue::text(
                GoogleAuthMode::ServiceAccount.as_str()
            )),
            &dependency
        ));
        assert!(!depends_on_matches(
            Some(&ProviderValue::text(GoogleAuthMode::ApiKey.as_str())),
            &dependency
        ));
        assert!(!depends_on_matches(None, &dependency));
    }

    #[test]
    fn fields_hide_until_their_dependency_value_matches() {
        let dependency = ProviderFieldDependency {
            key: "edition".to_owned(),
            equals: ProviderValue::text(GoogleEdition::Advanced.as_str()),
        };
        let hidden = field("location", Some(dependency));
        let shown = field("projectId", None);
        assert!(!field_visible(
            &hidden,
            &slice(&[(
                "edition",
                ProviderValue::text(GoogleEdition::Basic.as_str())
            )])
        ));
        assert!(field_visible(
            &hidden,
            &slice(&[(
                "edition",
                ProviderValue::text(GoogleEdition::Advanced.as_str())
            )])
        ));
        assert!(field_visible(&shown, &super::ProviderSlice::new()));
    }

    #[test]
    fn enum_index_falls_back_to_first_for_missing_values() {
        let values = ["basic".to_owned(), "advanced".to_owned()];
        assert_eq!(
            enum_index(&values, Some(&ProviderValue::text("advanced"))),
            1
        );
        assert_eq!(enum_index(&values, Some(&ProviderValue::text("ghost"))), 0);
        assert_eq!(enum_index(&values, Some(&ProviderValue::Clear)), 0);
        assert_eq!(enum_index(&values, None), 0);
    }

    #[test]
    fn set_slice_value_replaces_the_stored_value() {
        let mut current = slice(&[("enabled", ProviderValue::from(false))]);
        set_slice_value(&mut current, "enabled", ProviderValue::from(true));
        assert_eq!(
            current.get("enabled"),
            Some(&ProviderValue::Boolean { value: true })
        );
    }
}
