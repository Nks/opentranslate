use opentranslate_core::types::translation::SourceLanguageSelection;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LanguagePair {
    pub source: SourceLanguageSelection,
    pub target: Option<String>,
}

impl LanguagePair {
    #[must_use]
    pub fn auto() -> Self {
        Self {
            source: SourceLanguageSelection::Auto,
            target: None,
        }
    }
}

#[must_use]
pub fn apply_source_change(current: &LanguagePair, picked: Option<&str>) -> LanguagePair {
    let Some(code) = picked else {
        return LanguagePair {
            source: SourceLanguageSelection::Auto,
            target: current.target.clone(),
        };
    };
    let target_conflicts = current.target.as_deref() == Some(code);
    if !target_conflicts {
        return LanguagePair {
            source: SourceLanguageSelection::Explicit {
                code: code.to_owned(),
            },
            target: current.target.clone(),
        };
    }
    let previous_explicit_source = match &current.source {
        SourceLanguageSelection::Explicit { code } => Some(code.clone()),
        SourceLanguageSelection::Auto => None,
    };
    LanguagePair {
        source: SourceLanguageSelection::Explicit {
            code: code.to_owned(),
        },
        target: previous_explicit_source,
    }
}

#[must_use]
pub fn apply_target_change(current: &LanguagePair, picked: Option<&str>) -> LanguagePair {
    let Some(code) = picked else {
        return LanguagePair {
            source: current.source.clone(),
            target: None,
        };
    };
    let source_conflicts = match &current.source {
        SourceLanguageSelection::Explicit { code: source } => source == code,
        SourceLanguageSelection::Auto => false,
    };
    if !source_conflicts {
        return LanguagePair {
            source: current.source.clone(),
            target: Some(code.to_owned()),
        };
    }
    let promoted_source = current
        .target
        .as_ref()
        .map_or(SourceLanguageSelection::Auto, |target| {
            SourceLanguageSelection::Explicit {
                code: target.clone(),
            }
        });
    LanguagePair {
        source: promoted_source,
        target: Some(code.to_owned()),
    }
}

#[must_use]
pub fn swap_pair(current: &LanguagePair) -> LanguagePair {
    if current.source == SourceLanguageSelection::Auto {
        return current.clone();
    }
    let current_source = match &current.source {
        SourceLanguageSelection::Explicit { code } => Some(code.clone()),
        SourceLanguageSelection::Auto => None,
    };
    let current_target = current.target.clone().filter(|target| !target.is_empty());
    let mut next = current.clone();
    if let Some(target) = current_target {
        next.source = SourceLanguageSelection::Explicit { code: target };
    }
    if let Some(source) = current_source.filter(|source| !source.is_empty()) {
        next.target = Some(source);
    }
    next
}

#[cfg(test)]
mod tests {
    use super::{LanguagePair, apply_source_change, apply_target_change, swap_pair};
    use opentranslate_core::types::translation::SourceLanguageSelection;

    fn explicit(code: &str) -> SourceLanguageSelection {
        SourceLanguageSelection::Explicit {
            code: code.to_owned(),
        }
    }

    fn pair(source: SourceLanguageSelection, target: Option<&str>) -> LanguagePair {
        LanguagePair {
            source,
            target: target.map(str::to_owned),
        }
    }

    #[test]
    fn source_null_resets_to_auto_and_keeps_target_language_pair_14_18() {
        let next = apply_source_change(&pair(explicit("en"), Some("de")), None);
        assert_eq!(next.source, SourceLanguageSelection::Auto);
        assert_eq!(next.target.as_deref(), Some("de"));
    }

    #[test]
    fn source_pick_without_conflict_keeps_target_language_pair_23_31() {
        let next = apply_source_change(&pair(explicit("en"), Some("de")), Some("fr"));
        assert_eq!(next.source, explicit("fr"));
        assert_eq!(next.target.as_deref(), Some("de"));
    }

    #[test]
    fn source_pick_equal_to_target_moves_explicit_source_to_target_language_pair_33_43() {
        let next = apply_source_change(&pair(explicit("en"), Some("de")), Some("de"));
        assert_eq!(next.source, explicit("de"));
        assert_eq!(next.target.as_deref(), Some("en"));
    }

    #[test]
    fn source_pick_equal_to_target_from_auto_nulls_target_language_pair_33_43() {
        let next =
            apply_source_change(&pair(SourceLanguageSelection::Auto, Some("de")), Some("de"));
        assert_eq!(next.source, explicit("de"));
        assert_eq!(next.target, None);
    }

    #[test]
    fn target_null_clears_target_language_pair_50_54() {
        let next = apply_target_change(&pair(explicit("en"), Some("de")), None);
        assert_eq!(next.source, explicit("en"));
        assert_eq!(next.target, None);
    }

    #[test]
    fn target_pick_without_conflict_keeps_source_language_pair_60_65() {
        let next = apply_target_change(&pair(explicit("en"), Some("de")), Some("fr"));
        assert_eq!(next.source, explicit("en"));
        assert_eq!(next.target.as_deref(), Some("fr"));
    }

    #[test]
    fn target_pick_equal_to_explicit_source_promotes_old_target_language_pair_67_77() {
        let next = apply_target_change(&pair(explicit("en"), Some("de")), Some("en"));
        assert_eq!(next.source, explicit("de"));
        assert_eq!(next.target.as_deref(), Some("en"));
    }

    #[test]
    fn target_pick_equal_to_explicit_source_without_target_falls_to_auto_language_pair_67_77() {
        let next = apply_target_change(&pair(explicit("en"), None), Some("en"));
        assert_eq!(next.source, SourceLanguageSelection::Auto);
        assert_eq!(next.target.as_deref(), Some("en"));
    }

    #[test]
    fn swap_on_auto_is_a_no_op_index_vue_106_110() {
        let next = swap_pair(&pair(SourceLanguageSelection::Auto, Some("de")));
        assert_eq!(next, pair(SourceLanguageSelection::Auto, Some("de")));
    }

    #[test]
    fn swap_exchanges_explicit_codes_index_vue_111_120() {
        let next = swap_pair(&pair(explicit("en"), Some("de")));
        assert_eq!(next.source, explicit("de"));
        assert_eq!(next.target.as_deref(), Some("en"));
    }

    #[test]
    fn swap_without_target_keeps_source_and_sets_target_index_vue_114_120() {
        let next = swap_pair(&pair(explicit("en"), None));
        assert_eq!(next.source, explicit("en"));
        assert_eq!(next.target.as_deref(), Some("en"));
    }
}
