use crate::error::{CoreError, ErrorParts};
use crate::types::providers::ProviderDescriptorDto;

use super::descriptor::ProviderDescriptor;

pub(crate) struct ProviderRegistry {
    descriptors: Vec<ProviderDescriptor>,
}

impl Default for ProviderRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl ProviderRegistry {
    #[must_use]
    pub(crate) const fn new() -> Self {
        Self {
            descriptors: Vec::new(),
        }
    }

    pub(crate) fn register(&mut self, descriptor: ProviderDescriptor) -> Result<(), CoreError> {
        if self.has(descriptor.id) {
            return Err(plain_error(&format!(
                "provider \"{}\" is already registered",
                descriptor.id
            )));
        }
        if descriptor.secret_fields.len() > 1 {
            return Err(plain_error(&too_many_secrets_text(
                descriptor.id,
                descriptor.secret_fields.len(),
            )));
        }
        self.descriptors.push(descriptor);
        Ok(())
    }

    #[must_use]
    pub(crate) fn descriptors(&self) -> &[ProviderDescriptor] {
        &self.descriptors
    }

    #[must_use]
    pub(crate) fn get(&self, provider_id: &str) -> Option<&ProviderDescriptor> {
        self.descriptors
            .iter()
            .find(|descriptor| descriptor.id == provider_id)
    }

    #[must_use]
    pub(crate) fn has(&self, provider_id: &str) -> bool {
        self.get(provider_id).is_some()
    }

    #[must_use]
    pub(crate) fn dtos(&self) -> Vec<ProviderDescriptorDto> {
        self.descriptors
            .iter()
            .map(ProviderDescriptor::dto)
            .collect()
    }

    #[must_use]
    pub(crate) fn ids(&self) -> Vec<&'static str> {
        self.descriptors
            .iter()
            .map(|descriptor| descriptor.id)
            .collect()
    }
}

fn too_many_secrets_text(provider_id: &str, secret_count: usize) -> String {
    format!(
        "provider \"{provider_id}\" declares {secret_count} secret fields, but the secrets vault \
         currently stores one secret per provider. See backlog B-G-16 for the multi-secret \
         refactor."
    )
}

fn plain_error(message: &str) -> CoreError {
    CoreError::Unknown(ErrorParts::app("Error", message))
}

#[cfg(test)]
mod tests {
    use super::ProviderRegistry;
    use crate::error::ErrorCategory;
    use crate::providers::contract::TranslationProvider;
    use crate::providers::descriptor::{AdapterDeps, ProviderDescriptor};
    use crate::types::providers::ProviderSecretField;
    use crate::{CoreError, ErrorParts};
    use std::sync::Arc;

    fn reject_adapter(_deps: AdapterDeps) -> Result<Arc<dyn TranslationProvider>, CoreError> {
        Err(CoreError::Unknown(ErrorParts::app(
            "Error",
            "no adapter in test",
        )))
    }

    fn secret_field(key: &'static str) -> ProviderSecretField {
        ProviderSecretField {
            key: key.to_owned(),
            label: "key".to_owned(),
            description: None,
            placeholder: None,
            required: false,
        }
    }

    fn test_descriptor(id: &'static str, secret_keys: &[&'static str]) -> ProviderDescriptor {
        ProviderDescriptor {
            id,
            display_name: id,
            description: "test",
            settings_fields: Vec::new(),
            secret_fields: secret_keys.iter().copied().map(secret_field).collect(),
            create_adapter: reject_adapter,
        }
    }

    #[test]
    fn registration_keeps_shipped_order_registry_37() {
        let mut registry = ProviderRegistry::new();
        registry
            .register(test_descriptor("libretranslate", &[]))
            .unwrap();
        registry.register(test_descriptor("other", &[])).unwrap();
        assert_eq!(registry.ids(), ["libretranslate", "other"]);
        assert!(registry.has("other"));
        assert!(!registry.has("google"));
        assert_eq!(registry.get("other").unwrap().display_name, "other");
        assert_eq!(registry.dtos().len(), 2);
    }

    #[test]
    fn duplicate_id_is_rejected_with_the_typescript_text_registry_19() {
        let mut registry = ProviderRegistry::new();
        registry.register(test_descriptor("google", &[])).unwrap();
        let error = registry
            .register(test_descriptor("google", &[]))
            .unwrap_err();
        assert_eq!(error.category_id(), "unknown");
        assert_eq!(error.category(), ErrorCategory::InternalAppError);
        assert_eq!(error.error_name(), "Error");
        assert_eq!(
            error.parts().message,
            "provider \"google\" is already registered"
        );
        assert_eq!(registry.ids(), ["google"]);
    }

    #[test]
    fn multi_secret_descriptor_is_rejected_with_the_typescript_text_registry_29() {
        let mut registry = ProviderRegistry::new();
        let error = registry
            .register(test_descriptor("greedy", &["apiKey", "otherKey"]))
            .unwrap_err();
        assert_eq!(error.category_id(), "unknown");
        assert_eq!(error.error_name(), "Error");
        assert_eq!(
            error.parts().message,
            "provider \"greedy\" declares 2 secret fields, but the secrets vault currently \
             stores one secret per provider. See backlog B-G-16 for the multi-secret refactor."
        );
        assert!(!registry.has("greedy"));
    }

    #[test]
    fn single_secret_descriptor_is_accepted_registry_29() {
        let mut registry = ProviderRegistry::new();
        registry
            .register(test_descriptor("libretranslate", &["apiKey"]))
            .unwrap();
        assert!(registry.has("libretranslate"));
    }

    #[test]
    fn registry_is_send_and_sync() {
        fn assert_sync<T: Send + Sync>() {}
        assert_sync::<ProviderRegistry>();
    }
}
