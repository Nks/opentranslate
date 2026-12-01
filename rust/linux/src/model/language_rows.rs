use opentranslate_core::types::languages::Language;

pub const AUTO_PAYLOAD: &str = "__auto__";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PickRow {
    pub label: String,
    pub payload: String,
}

#[must_use]
pub fn language_rows(languages: &[Language], include_auto: bool) -> Vec<PickRow> {
    let mut rows: Vec<PickRow> = languages
        .iter()
        .map(|language| PickRow {
            label: language.name.clone(),
            payload: language.code.clone(),
        })
        .collect();
    if include_auto {
        rows.insert(
            0,
            PickRow {
                label: crate::copy::AUTO_DETECT_LABEL.to_owned(),
                payload: AUTO_PAYLOAD.to_owned(),
            },
        );
    }
    rows
}

#[must_use]
pub fn filtered_rows(rows: &[PickRow], query: &str, selected: Option<&str>) -> Vec<PickRow> {
    let term = query.trim().to_lowercase();
    if term.is_empty() {
        return rows.to_vec();
    }
    let auto_row = rows.iter().find(|row| row.payload == AUTO_PAYLOAD).cloned();
    let language_rows: Vec<&PickRow> = rows
        .iter()
        .filter(|row| row.payload != AUTO_PAYLOAD)
        .collect();
    let matched: Vec<PickRow> = language_rows
        .iter()
        .filter(|row| {
            row.label.to_lowercase().contains(&term) || row.payload.to_lowercase().contains(&term)
        })
        .map(|row| (*row).clone())
        .collect();
    let selected_row: Option<PickRow> = selected
        .and_then(|code| language_rows.iter().find(|row| row.payload == code))
        .map(|row| (*row).clone());
    let mut prefix: Vec<PickRow> = Vec::new();
    if let Some(auto) = auto_row {
        prefix.push(auto);
    }
    if let Some(selected) = &selected_row {
        prefix.push((*selected).clone());
    }
    let selected_payload = selected_row.as_ref().map(|row| row.payload.clone());
    prefix.extend(
        matched
            .into_iter()
            .filter(|row| Some(&row.payload) != selected_payload.as_ref()),
    );
    prefix
}

#[cfg(test)]
mod tests {
    use super::{AUTO_PAYLOAD, filtered_rows, language_rows};
    use opentranslate_core::types::languages::Language;

    fn language(code: &str, name: &str, target: bool) -> Language {
        Language {
            code: code.to_owned(),
            name: name.to_owned(),
            provider_code: code.to_owned(),
            supports_source: true,
            supports_target: target,
        }
    }

    #[test]
    fn auto_detect_is_pinned_first_for_source_language_selector_17_50() {
        let rows = language_rows(
            &[
                language("en", "English", true),
                language("de", "German", true),
            ],
            true,
        );
        assert_eq!(rows[0].payload, AUTO_PAYLOAD);
        assert_eq!(rows[0].label, "Auto Detect");
        assert_eq!(rows[1].payload, "en");
        assert_eq!(rows.len(), 3);
    }

    #[test]
    fn target_rows_have_no_auto_option_language_selector_44_50() {
        let rows = language_rows(&[language("de", "German", true)], false);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].payload, "de");
    }

    #[test]
    fn empty_query_returns_all_rows_in_order_language_selector_63_65() {
        let rows = language_rows(
            &[
                language("en", "English", true),
                language("fr", "French", true),
            ],
            true,
        );
        assert_eq!(filtered_rows(&rows, "   ", Some("fr")), rows);
    }

    #[test]
    fn filter_matches_name_or_code_substrings_case_insensitively_language_selector_67_72() {
        let rows = language_rows(
            &[
                language("en", "English", true),
                language("fr", "French", true),
                language("de", "German", true),
            ],
            false,
        );
        let matched = filtered_rows(&rows, "MAN", None);
        assert_eq!(
            matched
                .iter()
                .map(|row| row.payload.as_str())
                .collect::<Vec<_>>(),
            ["de"]
        );
        let matched = filtered_rows(&rows, "fr", None);
        assert_eq!(
            matched
                .iter()
                .map(|row| row.payload.as_str())
                .collect::<Vec<_>>(),
            ["fr"]
        );
    }

    #[test]
    fn filtered_source_list_pins_auto_then_selected_language_selector_74_88() {
        let rows = language_rows(
            &[
                language("en", "English", true),
                language("fr", "French", true),
                language("de", "German", true),
            ],
            true,
        );
        let filtered = filtered_rows(&rows, "ish", Some("fr"));
        let payloads: Vec<&str> = filtered.iter().map(|row| row.payload.as_str()).collect();
        assert_eq!(payloads, [AUTO_PAYLOAD, "fr", "en"]);
    }

    #[test]
    fn filter_prefix_excludes_selected_from_matches_language_selector_75_77() {
        let rows = language_rows(
            &[
                language("fr", "French", true),
                language("de", "German", true),
            ],
            false,
        );
        let filtered = filtered_rows(&rows, "fren", Some("fr"));
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].payload, "fr");
    }
}
