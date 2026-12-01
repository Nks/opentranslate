use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "ffi", derive(uniffi::Record))]
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ParsedShortcut {
    pub modifier: String,
    pub modifiers: Vec<String>,
    pub key: String,
    pub chord: String,
}

#[cfg(test)]
mod tests {
    use super::ParsedShortcut;
    use crate::types::test_support::assert_round_trips;

    #[test]
    fn parsed_double_chord_on_darwin_main_process_101_137() {
        assert_round_trips::<ParsedShortcut>(
            r#"{"modifier":"meta","modifiers":["meta"],"key":"C","chord":"double"}"#,
        );
    }

    #[test]
    fn parsed_single_chord_on_linux_main_process_101_134() {
        assert_round_trips::<ParsedShortcut>(
            r#"{"modifier":"ctrl","modifiers":["ctrl"],"key":"K","chord":"single"}"#,
        );
    }

    #[test]
    fn parsed_canonical_modifier_order_main_process_135() {
        assert_round_trips::<ParsedShortcut>(
            r#"{"modifier":"meta","modifiers":["meta","shift"],"key":"T","chord":"single"}"#,
        );
    }
}
