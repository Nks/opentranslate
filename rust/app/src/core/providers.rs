//! The `providers:list`, `provider:switch` and `language:list` channels:
//! registry answers, adapter activation with the settings slice and vault
//! secret wiring, the per-provider language cache, and the main-side
//! selection revalidation, ported from `electron/services/translation/
//! handlers.ts` and `electron/services/language-catalog/catalog.ts` per
//! `rust/research/ipc-translation.md` 2.1, 2.2 and 2.6.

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
    LanguageListRequest, ProviderCapabilities, ProviderDescriptorDto, ProviderSwitchRequest,
    ProviderSwitchResponse, Selection,
};

impl Core {
    /// `providers:list`: the shipped descriptors, `google` then
    /// `libretranslate`, exactly as registered. Never fails.
    #[must_use]
    pub fn providers_list(&self) -> Vec<ProviderDescriptorDto> {
        self.registry.dtos()
    }

    /// `provider:switch`: activates the provider's adapter from the current
    /// settings slice, loads its languages and capabilities as the shipped
    /// handler does, and replaces the main-side selection with the
    /// revalidated one. A provider that answers with an error is still
    /// activated so the user can fix settings: the failure then travels in
    /// the `error` field with empty languages and all-false capabilities, and
    /// the language cache keeps its previous entry.
    ///
    /// # Errors
    /// `internal_app_error` for a provider id outside the registry; an
    /// adapter built from an unusable settings slice is rejected the same
    /// way before activation.
    pub async fn provider_switch(
        &self,
        request: &ProviderSwitchRequest,
    ) -> Result<ProviderSwitchResponse, CoreError> {
        let provider_id = js_template_string(request.provider_id.as_ref());
        let Some(descriptor) = self.registry.get(&provider_id) else {
            return Err(app_message_error(
                ErrorCategory::InternalAppError,
                &format!("unknown provider \"{provider_id}\""),
            ));
        };
        let settings = self
            .settings_get()?
            .providers
            .get(&provider_id)
            .cloned()
            .unwrap_or(Value::Null);
        let adapter = self.build_adapter(descriptor, settings)?;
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

    /// `language:list`: the cached catalog for the provider; when nothing is
    /// cached and the provider is the live adapter, one refresh replaces the
    /// cache entry; otherwise an empty list. A zero-length cache never
    /// satisfies the cache hit, so an empty catalog re-fetches every call.
    ///
    /// # Errors
    /// Only a live refresh can fail: the adapter's provider errors propagate.
    /// A cached hit and an unknown provider never throw.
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
        match self.refresh_languages(adapter).await {
            Ok(languages) => match adapter.get_capabilities().await {
                Ok(capabilities) => (languages, capabilities, None),
                Err(error) => (
                    languages,
                    disabled_capabilities(),
                    Some(error.parts().message.clone()),
                ),
            },
            Err(error) => (
                Vec::new(),
                disabled_capabilities(),
                Some(error.parts().message.clone()),
            ),
        }
    }

    async fn refresh_languages(
        &self,
        adapter: &Arc<dyn TranslationProvider>,
    ) -> Result<Vec<Language>, CoreError> {
        let fresh = adapter.get_supported_languages().await?;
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

fn disabled_capabilities() -> ProviderCapabilities {
    ProviderCapabilities {
        text_translation: false,
        language_detection: false,
        supported_languages_discovery: false,
        document_translation: false,
    }
}
