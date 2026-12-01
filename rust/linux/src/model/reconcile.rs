use opentranslate_core::types::languages::Language;
use opentranslate_core::types::translation::SourceLanguageSelection;

#[must_use]
pub fn reconcile_target(
    previous: Option<&String>,
    from_main: Option<&String>,
    languages: &[Language],
) -> Option<String> {
    let Some(previous) = previous else {
        return from_main.cloned();
    };
    let still_supported = languages
        .iter()
        .any(|language| language.supports_target && &language.code == previous);
    if still_supported {
        Some(previous.clone())
    } else {
        from_main.cloned()
    }
}

#[must_use]
pub fn reconcile_source(
    previous: &SourceLanguageSelection,
    from_main: &SourceLanguageSelection,
    languages: &[Language],
) -> SourceLanguageSelection {
    let SourceLanguageSelection::Explicit { code } = previous else {
        return from_main.clone();
    };
    let still_supported = languages
        .iter()
        .any(|language| language.supports_source && &language.code == code);
    if still_supported {
        previous.clone()
    } else {
        from_main.clone()
    }
}

#[must_use]
pub fn pick_fallback_target(
    history: &[String],
    detected_source_code: &str,
    current_target: Option<&String>,
) -> Option<String> {
    history
        .iter()
        .find(|candidate| {
            candidate.as_str() != detected_source_code
                && current_target.is_none_or(|target| *candidate != target)
        })
        .cloned()
}

#[must_use]
pub fn pick_first_supported_target(
    reconciled_target: Option<String>,
    languages: &[Language],
) -> Option<String> {
    reconciled_target.or_else(|| {
        languages
            .iter()
            .find(|language| language.supports_target)
            .map(|language| language.code.clone())
    })
}

#[cfg(test)]
mod tests {
    use super::{
        pick_fallback_target, pick_first_supported_target, reconcile_source, reconcile_target,
    };
    use opentranslate_core::types::languages::Language;
    use opentranslate_core::types::translation::SourceLanguageSelection;

    fn language(code: &str, source: bool, target: bool) -> Language {
        Language {
            code: code.to_owned(),
            name: code.to_owned(),
            provider_code: code.to_owned(),
            supports_source: source,
            supports_target: target,
        }
    }

    fn explicit(code: &str) -> SourceLanguageSelection {
        SourceLanguageSelection::Explicit {
            code: code.to_owned(),
        }
    }

    #[test]
    fn reconcile_target_null_takes_main_selection_reconcile_ts_4_8() {
        let result = reconcile_target(None, Some(&"de".to_owned()), &[]);
        assert_eq!(result.as_deref(), Some("de"));
    }

    #[test]
    fn reconcile_target_keeps_previous_when_still_supported_reconcile_ts_12_17() {
        let languages = vec![language("fr", true, true)];
        let result = reconcile_target(Some(&"fr".to_owned()), Some(&"de".to_owned()), &languages);
        assert_eq!(result.as_deref(), Some("fr"));
    }

    #[test]
    fn reconcile_target_falls_to_main_when_unsupported_reconcile_ts_12_17() {
        let languages = vec![language("fr", true, false)];
        let result = reconcile_target(Some(&"de".to_owned()), Some(&"es".to_owned()), &languages);
        assert_eq!(result.as_deref(), Some("es"));
    }

    #[test]
    fn reconcile_source_auto_takes_main_reconcile_ts_24_27() {
        let result = reconcile_source(
            &SourceLanguageSelection::Auto,
            &explicit("de"),
            &[language("en", true, true)],
        );
        assert_eq!(result, explicit("de"));
    }

    #[test]
    fn reconcile_source_explicit_keeps_when_supported_reconcile_ts_29_33() {
        let result = reconcile_source(
            &explicit("en"),
            &explicit("de"),
            &[language("en", true, true)],
        );
        assert_eq!(result, explicit("en"));
    }

    #[test]
    fn reconcile_source_explicit_falls_to_main_when_lost_reconcile_ts_29_33() {
        let result = reconcile_source(&explicit("en"), &explicit("de"), &[]);
        assert_eq!(result, explicit("de"));
    }

    #[test]
    fn fallback_target_skips_detected_and_current_reconcile_ts_36_51() {
        let history = ["de".to_owned(), "es".to_owned(), "fr".to_owned()];
        let picked = pick_fallback_target(&history, "es", Some(&"de".to_owned()));
        assert_eq!(picked.as_deref(), Some("fr"));
    }

    #[test]
    fn fallback_target_null_without_candidate_reconcile_ts_41_50() {
        let history = ["es".to_owned()];
        let picked = pick_fallback_target(&history, "es", Some(&"es".to_owned()));
        assert_eq!(picked, None);
    }

    #[test]
    fn first_supported_target_only_when_reconciled_null_use_translation_148_159() {
        let languages = vec![language("en", true, false), language("de", true, true)];
        assert_eq!(
            pick_first_supported_target(Some("fr".to_owned()), &languages).as_deref(),
            Some("fr")
        );
        assert_eq!(
            pick_first_supported_target(None, &languages).as_deref(),
            Some("de")
        );
        assert_eq!(pick_first_supported_target(None, &[]), None);
    }
}
