use std::collections::HashMap;
use std::sync::Arc;
use std::sync::MutexGuard;
use std::sync::PoisonError;

use serde_json::Value;

use crate::core::Core;
use crate::core::catalog::revalidate_selection;
use crate::core::deps::AdapterSleeper;
use crate::error::{CoreError, ErrorCategory};
use crate::http::app_message_error;
use crate::providers::{AdapterDeps, ProviderDescriptor, SecretReader, TranslationProvider};
use crate::types::js_template_string;
use crate::types::languages::Language;
use crate::types::providers::{
    LanguageListRequest, ProviderCapabilities, ProviderCheckResponse, ProviderDescriptorDto,
    ProviderSwitchRequest, ProviderSwitchResponse, Selection,
};

impl Core {
    #[must_use]
    pub fn providers_list(&self) -> Vec<ProviderDescriptorDto> {
        self.registry.dtos()
    }

    pub async fn provider_switch(
        &self,
        request: &ProviderSwitchRequest,
    ) -> Result<ProviderSwitchResponse, CoreError> {
        let provider_id = js_template_string(request.provider_id.as_ref());
        let adapter = self.open_adapter(&provider_id)?;
        self.install_adapter(Arc::clone(&adapter));
        let (languages, capabilities, error) = self.connect(&adapter).await;
        let selection = self.revalidate_current_selection(&languages);
        Ok(ProviderSwitchResponse {
            languages,
            capabilities,
            selection,
            error,
        })
    }

    pub async fn provider_check(
        &self,
        provider_id: &str,
    ) -> Result<ProviderCheckResponse, CoreError> {
        let adapter = self.open_adapter(provider_id)?;
        let probe = probe(&adapter, |_| {}).await;
        Ok(ProviderCheckResponse {
            language_count: probe.language_count(),
            capabilities: probe.capabilities,
            error: probe.error,
        })
    }

    pub async fn language_list(
        &self,
        request: &LanguageListRequest,
    ) -> Result<Vec<Language>, CoreError> {
        let provider_id = js_template_string(request.provider_id.as_ref());
        let cached = self.cached_languages(&provider_id);
        if !cached.is_empty() {
            return Ok(cached);
        }
        if let Some(adapter) = self.current_adapter()
            && adapter.id() == provider_id
        {
            return self.refresh_languages(&adapter).await;
        }
        Ok(Vec::new())
    }

    fn open_adapter(&self, provider_id: &str) -> Result<Arc<dyn TranslationProvider>, CoreError> {
        let Some(descriptor) = self.registry.get(provider_id) else {
            return Err(app_message_error(
                ErrorCategory::InternalAppError,
                &format!("unknown provider \"{provider_id}\""),
            ));
        };
        let settings = self
            .settings_get()?
            .providers
            .get(provider_id)
            .cloned()
            .unwrap_or(Value::Null);
        self.build_adapter(descriptor, settings)
    }

    fn build_adapter(
        &self,
        descriptor: &ProviderDescriptor,
        settings: Value,
    ) -> Result<Arc<dyn TranslationProvider>, CoreError> {
        (descriptor.create_adapter)(AdapterDeps {
            settings,
            get_secret: self.secret_reader(descriptor),
            clock: Arc::clone(&self.clock),
            sleeper: Arc::new(AdapterSleeper(Arc::clone(&self.sleeper))),
            token_url_override: self.token_url_override.clone(),
            api_base_url_override: self.api_base_url_override.clone(),
        })
    }

    fn secret_reader(&self, descriptor: &ProviderDescriptor) -> SecretReader {
        let expected_field = descriptor
            .secret_fields
            .first()
            .map(|field| field.key.clone());
        let vault = Arc::clone(&self.vault_read);
        let provider_id = descriptor.id.to_owned();
        Arc::new(move |field_key: &str| {
            if expected_field.as_deref() != Some(field_key) {
                return Ok(None);
            }
            vault.read_secret(&provider_id)
        })
    }

    async fn connect(
        &self,
        adapter: &Arc<dyn TranslationProvider>,
    ) -> (Vec<Language>, ProviderCapabilities, Option<String>) {
        let provider_id = adapter.id();
        let probe = probe(adapter, |languages| {
            self.cache_languages(provider_id, languages);
        })
        .await;
        (
            probe.languages.unwrap_or_default(),
            probe.capabilities,
            probe.error,
        )
    }

    async fn refresh_languages(
        &self,
        adapter: &Arc<dyn TranslationProvider>,
    ) -> Result<Vec<Language>, CoreError> {
        let fresh = fetch_languages(adapter).await?;
        self.cache_languages(adapter.id(), &fresh);
        Ok(fresh)
    }

    fn cached_languages(&self, provider_id: &str) -> Vec<Language> {
        self.lock_language_cache()
            .get(provider_id)
            .cloned()
            .unwrap_or_default()
    }

    fn cache_languages(&self, provider_id: &str, languages: &[Language]) {
        self.lock_language_cache()
            .insert(provider_id.to_owned(), languages.to_vec());
    }

    fn revalidate_current_selection(&self, languages: &[Language]) -> Selection {
        let mut current = self.lock_current_selection();
        let next = revalidate_selection(&current, languages);
        *current = next.clone();
        next
    }

    fn lock_language_cache(&self) -> MutexGuard<'_, HashMap<String, Vec<Language>>> {
        self.language_cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn lock_current_selection(&self) -> MutexGuard<'_, Selection> {
        self.current_selection
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

struct ProviderProbe {
    languages: Option<Vec<Language>>,
    capabilities: ProviderCapabilities,
    error: Option<String>,
}

impl ProviderProbe {
    fn language_count(&self) -> u32 {
        self.languages.as_ref().map_or(0, |languages| {
            u32::try_from(languages.len()).unwrap_or(u32::MAX)
        })
    }
}

async fn fetch_languages(
    adapter: &Arc<dyn TranslationProvider>,
) -> Result<Vec<Language>, CoreError> {
    adapter.get_supported_languages().await
}

async fn probe(
    adapter: &Arc<dyn TranslationProvider>,
    on_languages: impl FnOnce(&[Language]),
) -> ProviderProbe {
    match fetch_languages(adapter).await {
        Ok(languages) => {
            on_languages(&languages);
            match adapter.get_capabilities().await {
                Ok(capabilities) => ProviderProbe {
                    languages: Some(languages),
                    capabilities,
                    error: None,
                },
                Err(error) => ProviderProbe {
                    languages: Some(languages),
                    capabilities: disabled_capabilities(),
                    error: Some(error.parts().message.clone()),
                },
            }
        }
        Err(error) => ProviderProbe {
            languages: None,
            capabilities: disabled_capabilities(),
            error: Some(error.parts().message.clone()),
        },
    }
}

fn disabled_capabilities() -> ProviderCapabilities {
    ProviderCapabilities {
        text_translation: false,
        language_detection: false,
        supported_languages_discovery: false,
        document_translation: false,
    }
}
