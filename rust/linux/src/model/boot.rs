use opentranslate_core::types::providers::ProviderDescriptorDto;
use opentranslate_core::types::settings::{ActiveProviderSelection, ProvidersFile};
use opentranslate_core::types::translation::SourceLanguageSelection;

#[derive(Clone, Debug)]
pub struct HydratedSelection {
    pub active_provider_id: Option<String>,
    pub source: SourceLanguageSelection,
    pub target: Option<String>,
}

#[must_use]
pub fn enabled_provider_ids(
    descriptors: &[ProviderDescriptorDto],
    providers: &ProvidersFile,
) -> Vec<String> {
    descriptors
        .iter()
        .filter(|descriptor| match descriptor.id.as_str() {
            "google" => providers.google.enabled,
            "libretranslate" => providers.libretranslate.enabled,
            _ => false,
        })
        .map(|descriptor| descriptor.id.clone())
        .collect()
}

#[must_use]
pub fn hydrate_selection(
    descriptors: &[ProviderDescriptorDto],
    saved: &ActiveProviderSelection,
) -> HydratedSelection {
    let known = saved
        .provider_id
        .as_ref()
        .is_some_and(|id| descriptors.iter().any(|descriptor| &descriptor.id == id));
    HydratedSelection {
        active_provider_id: known.then(|| saved.provider_id.clone()).flatten(),
        source: saved.source_selection.clone(),
        target: saved.target_language.clone(),
    }
}

#[must_use]
pub fn bootstrap_choice(
    descriptors: &[ProviderDescriptorDto],
    enabled_ids: &[String],
    restored_id: Option<&String>,
) -> Option<String> {
    let restored_is_known =
        restored_id.is_some_and(|id| descriptors.iter().any(|descriptor| &descriptor.id == id));
    if restored_is_known {
        return restored_id.cloned();
    }
    enabled_ids.first().cloned()
}

#[cfg(test)]
mod tests {
    use super::{bootstrap_choice, enabled_provider_ids, hydrate_selection};
    use opentranslate_core::types::providers::ProviderDescriptorDto;
    use opentranslate_core::types::settings::{
        ActiveProviderSelection, GoogleSettings, LibreSettings, ProvidersFile,
    };
    use opentranslate_core::types::translation::SourceLanguageSelection;

    fn descriptor(id: &str) -> ProviderDescriptorDto {
        ProviderDescriptorDto {
            id: id.to_owned(),
            display_name: id.to_owned(),
            description: String::new(),
            settings_fields: Vec::new(),
            secret_fields: Vec::new(),
        }
    }

    fn selection(
        provider: Option<&str>,
        source: SourceLanguageSelection,
        target: Option<&str>,
    ) -> ActiveProviderSelection {
        ActiveProviderSelection {
            provider_id: provider.map(str::to_owned),
            source_selection: source,
            target_language: target.map(str::to_owned),
        }
    }

    #[test]
    fn enabled_only_when_the_slice_is_enabled_providers_ts_44_45() {
        let descriptors = vec![descriptor("google"), descriptor("libretranslate")];
        let settings = ProvidersFile {
            google: GoogleSettings {
                enabled: true,
                ..GoogleSettings::default()
            },
            libretranslate: LibreSettings::default(),
        };
        assert_eq!(
            enabled_provider_ids(&descriptors, &settings),
            ["google".to_owned()]
        );
    }

    #[test]
    fn unknown_restored_provider_id_drops_to_null_providers_ts_57_65() {
        let descriptors = vec![descriptor("google")];
        let saved = selection(Some("ghost"), SourceLanguageSelection::Auto, Some("de"));
        let hydrated = hydrate_selection(&descriptors, &saved);
        assert_eq!(hydrated.active_provider_id, None);
        assert_eq!(hydrated.target.as_deref(), Some("de"));
    }

    #[test]
    fn known_restored_selection_hydrates_as_stored_providers_ts_57_65() {
        let descriptors = vec![descriptor("google")];
        let saved = selection(
            Some("google"),
            SourceLanguageSelection::Explicit {
                code: "fr".to_owned(),
            },
            Some("de"),
        );
        let hydrated = hydrate_selection(&descriptors, &saved);
        assert_eq!(hydrated.active_provider_id.as_deref(), Some("google"));
        assert_eq!(
            hydrated.source,
            SourceLanguageSelection::Explicit {
                code: "fr".to_owned()
            }
        );
        assert_eq!(hydrated.target.as_deref(), Some("de"));
    }

    #[test]
    fn restored_known_provider_wins_bootstrap_use_provider_bootstrap_9_14() {
        let descriptors = vec![descriptor("google"), descriptor("libretranslate")];
        let enabled = ["libretranslate".to_owned()];
        let choice = bootstrap_choice(&descriptors, &enabled, Some(&"google".to_owned()));
        assert_eq!(choice.as_deref(), Some("google"));
    }

    #[test]
    fn unknown_restored_falls_to_first_enabled_use_provider_bootstrap_19_25() {
        let descriptors = vec![descriptor("google"), descriptor("libretranslate")];
        let enabled = ["libretranslate".to_owned(), "google".to_owned()];
        let choice = bootstrap_choice(&descriptors, &enabled, Some(&"ghost".to_owned()));
        assert_eq!(choice.as_deref(), Some("libretranslate"));
    }

    #[test]
    fn no_enabled_and_no_restored_bootstraps_to_nothing_use_provider_bootstrap_21_23() {
        let descriptors = vec![descriptor("google")];
        assert_eq!(bootstrap_choice(&descriptors, &[], None), None);
    }
}
