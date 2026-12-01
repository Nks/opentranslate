//! Provider contract, runtime registry and adapters, ported from
//! `shared/providers/` and `electron/providers/` per
//! `rust/research/ipc-translation.md` sections 3.2 to 3.4 and `rust/CONTRACT.md`
//! 3.4. Adding a provider means adding one submodule and one line in
//! `shipped_descriptors`; no shipped adapter is edited for it.

#![allow(dead_code)]
#![allow(clippy::module_name_repetitions)]

mod contract;
mod descriptor;
mod google;
mod libretranslate;
mod normalize_language;
mod registry;

#[cfg(test)]
mod test_support;

use crate::error::CoreError;

pub(crate) use contract::{
    DocumentTranslationInput, ProviderTranslationInput, TranslationProvider,
};
pub(crate) use descriptor::{AdapterDeps, ProviderDescriptor, SecretReader};
pub(crate) use google::Sleeper;
pub(crate) use registry::ProviderRegistry;

/// The shipped order is the `providers:list` order (CONTRACT.md 3.4), matching
/// `electron/providers/index.ts`: `google` then `libretranslate`.
fn shipped_descriptors() -> Vec<ProviderDescriptor> {
    vec![
        google::provider_descriptor(),
        libretranslate::provider_descriptor(),
    ]
}

pub(crate) fn builtin_provider_registry() -> Result<ProviderRegistry, CoreError> {
    let mut registry = ProviderRegistry::new();
    for descriptor in shipped_descriptors() {
        registry.register(descriptor)?;
    }
    Ok(registry)
}

#[must_use]
pub(crate) fn known_provider_ids() -> Vec<&'static str> {
    shipped_descriptors()
        .into_iter()
        .map(|descriptor| descriptor.id)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{builtin_provider_registry, known_provider_ids};

    #[test]
    fn builtin_registry_ships_google_then_libretranslate() {
        let registry = builtin_provider_registry().unwrap();
        assert_eq!(registry.ids(), ["google", "libretranslate"]);
        assert!(registry.has("google"));
        assert!(registry.has("libretranslate"));
    }

    #[test]
    fn known_provider_ids_matches_the_builtin_registry() {
        let registry = builtin_provider_registry().unwrap();
        assert_eq!(known_provider_ids(), registry.ids());
    }
}
