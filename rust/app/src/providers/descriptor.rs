use std::sync::Arc;

use crate::error::CoreError;
use crate::history::Clock;
use crate::providers::google::Sleeper;
use crate::types::providers::{ProviderDescriptorDto, ProviderSecretField, ProviderSettingsField};
use crate::types::settings::ProvidersFile;

use super::contract::TranslationProvider;

pub(crate) type SecretReader = Arc<dyn Fn(&str) -> Result<Option<String>, CoreError> + Send + Sync>;

pub(crate) struct AdapterDeps {
    pub(crate) settings: ProvidersFile,
    pub(crate) get_secret: SecretReader,
    pub(crate) clock: Arc<dyn Clock>,
    pub(crate) sleeper: Arc<dyn Sleeper>,
    pub(crate) token_url_override: Option<String>,
    pub(crate) api_base_url_override: Option<String>,
}

pub(crate) type CreateAdapter = fn(AdapterDeps) -> Result<Arc<dyn TranslationProvider>, CoreError>;

pub(crate) struct ProviderDescriptor {
    pub(crate) id: &'static str,
    pub(crate) display_name: &'static str,
    pub(crate) description: &'static str,
    pub(crate) settings_fields: Vec<ProviderSettingsField>,
    pub(crate) secret_fields: Vec<ProviderSecretField>,
    pub(crate) create_adapter: CreateAdapter,
}

impl ProviderDescriptor {
    #[must_use]
    pub(crate) fn dto(&self) -> ProviderDescriptorDto {
        ProviderDescriptorDto {
            id: self.id.to_owned(),
            display_name: self.display_name.to_owned(),
            description: self.description.to_owned(),
            settings_fields: self.settings_fields.clone(),
            secret_fields: self.secret_fields.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{AdapterDeps, CreateAdapter, ProviderDescriptor, SecretReader};
    use crate::error::CoreError;
    use crate::providers::contract::TranslationProvider;
    use crate::providers::test_support::{FixedClock, NoopSleeper};
    use crate::types::settings::ProvidersFile;
    use std::sync::Arc;

    fn reject_adapter(_deps: AdapterDeps) -> Result<Arc<dyn TranslationProvider>, CoreError> {
        Err(CoreError::InternalAppError {
            message: "no adapter in test".to_owned(),
        })
    }

    fn test_descriptor(id: &'static str) -> ProviderDescriptor {
        ProviderDescriptor {
            id,
            display_name: "Fake",
            description: "test",
            settings_fields: Vec::new(),
            secret_fields: Vec::new(),
            create_adapter: reject_adapter as CreateAdapter,
        }
    }

    #[test]
    fn dto_carries_only_the_ipc_fields() {
        let dto_value = serde_json::to_value(test_descriptor("x").dto()).unwrap();
        let mut keys: Vec<&str> = dto_value
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            [
                "description",
                "displayName",
                "id",
                "secretFields",
                "settingsFields"
            ]
        );
    }

    #[test]
    fn create_adapter_member_stays_unserialized() {
        let reader: SecretReader = Arc::new(|_field: &str| Ok(None));
        match (test_descriptor("x").create_adapter)(AdapterDeps {
            settings: ProvidersFile::default(),
            get_secret: reader,
            clock: Arc::new(FixedClock),
            sleeper: Arc::new(NoopSleeper),
            token_url_override: None,
            api_base_url_override: None,
        }) {
            Ok(_) => panic!("test factory must refuse"),
            Err(error) => assert_eq!(error.message(), "no adapter in test"),
        }
    }
}
