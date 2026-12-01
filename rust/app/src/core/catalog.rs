//! The per-provider language cache and the selection revalidation rules of
//! `electron/services/language-catalog/catalog.ts`, ported per
//! `rust/research/ipc-translation.md` 2.2.1.

use std::collections::HashSet;

use crate::types::languages::Language;
use crate::types::providers::Selection;
use crate::types::translation::SourceLanguageSelection;

pub(crate) fn revalidate_selection(current: &Selection, languages: &[Language]) -> Selection {
    let source_codes: HashSet<&str> = languages
        .iter()
        .filter(|language| language.supports_source)
        .map(|language| language.code.as_str())
        .collect();
    let target_codes: HashSet<&str> = languages
        .iter()
        .filter(|language| language.supports_target)
        .map(|language| language.code.as_str())
        .collect();

    Selection {
        source: revalidate_source(&current.source, &source_codes),
        target: revalidate_target(current.target.as_deref(), &target_codes, languages),
    }
}

fn revalidate_source(
    source: &SourceLanguageSelection,
    source_codes: &HashSet<&str>,
) -> SourceLanguageSelection {
    match source {
        SourceLanguageSelection::Explicit { code } if !source_codes.contains(code.as_str()) => {
            SourceLanguageSelection::Auto
        }
        kept => kept.clone(),
    }
}

fn revalidate_target(
    target: Option<&str>,
    target_codes: &HashSet<&str>,
    languages: &[Language],
) -> Option<String> {
    match target {
        Some(target) if !target_codes.contains(target) => languages
            .iter()
            .find(|language| language.supports_target)
            .map(|language| language.code.clone()),
        kept => kept.map(str::to_owned),
    }
}
