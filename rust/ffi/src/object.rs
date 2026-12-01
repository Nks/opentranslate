#![allow(
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::needless_pass_by_value
)]

use std::path::Path;
use std::sync::Arc;

use opentranslate_core::Core;
use opentranslate_core::deps::CoreEvents;
use opentranslate_core::error::{CoreError, ErrorParts};
use opentranslate_core::types::languages::Language;
use opentranslate_core::types::providers::ProviderSwitchResponse;
use opentranslate_core::types::secrets::{SecretsSetResponse, SecretsTestResponse};
use opentranslate_core::types::settings::CredentialProfile;
use opentranslate_core::types::settings::PickFileResponse;

use crate::deps::build_core;
#[cfg(feature = "test-vault")]
use crate::deps::build_core_with_test_vault;
use crate::records::{
    FfiHistoryAddRequest, FfiHistoryDeleteRequest, FfiHistoryEntry, FfiHistoryListRequest,
    FfiHistorySearchRequest, FfiHistoryToggleRequest, FfiLanguageDetectionResult,
    FfiLanguageListRequest, FfiProviderDescriptorDto, FfiProviderSwitchRequest,
    FfiSecretsSetRequest, FfiSecretsTestRequest, FfiSettingsPatch, FfiSettingsSnapshot,
    FfiTranslationInput, FfiTranslationOutput,
};

#[derive(uniffi::Object)]
pub struct CoreObject {
    core: Arc<Core>,
}

async fn run_blocking<T>(
    task: impl FnOnce() -> Result<T, CoreError> + Send + 'static,
) -> Result<T, CoreError>
where
    T: Send + 'static,
{
    tokio::task::spawn_blocking(task)
        .await
        .map_err(blocking_join_error)?
}

fn blocking_join_error(error: tokio::task::JoinError) -> CoreError {
    let text = error.to_string();
    CoreError::Unknown(ErrorParts::with_detail("Error", &text, "", &text))
}

#[uniffi::export]
impl CoreObject {
    #[uniffi::constructor]
    pub fn new(data_dir: String, events: Arc<dyn CoreEvents>) -> Result<Arc<Self>, CoreError> {
        Ok(Arc::new(Self {
            core: Arc::new(build_core(Path::new(&data_dir), events)?),
        }))
    }

    #[must_use]
    pub fn providers_list(&self) -> Vec<FfiProviderDescriptorDto> {
        self.core
            .providers_list()
            .into_iter()
            .map(Into::into)
            .collect()
    }

    pub fn translate_cancel(&self) {
        self.core.translate_cancel();
    }
}

#[cfg(feature = "test-vault")]
#[uniffi::export]
impl CoreObject {
    /// Builds the core over `SecretsVault::in_memory`: secret material lives
    /// only in this process, nothing reaches the OS keystore. Compiled only
    /// with the `test-vault` cargo feature, which the `XCUITest` build enables
    /// and no shipped build ever does.
    #[uniffi::constructor]
    pub fn new_with_test_vault(
        data_dir: String,
        events: Arc<dyn CoreEvents>,
    ) -> Result<Arc<Self>, CoreError> {
        Ok(Arc::new(Self {
            core: Arc::new(build_core_with_test_vault(Path::new(&data_dir), events)?),
        }))
    }
}

#[uniffi::export(async_runtime = "tokio")]
impl CoreObject {
    pub async fn settings_get(&self) -> Result<FfiSettingsSnapshot, CoreError> {
        let core = Arc::clone(&self.core);
        run_blocking(move || core.settings_get().map(Into::into)).await
    }

    pub async fn settings_update(
        &self,
        patch: FfiSettingsPatch,
    ) -> Result<FfiSettingsSnapshot, CoreError> {
        let core = Arc::clone(&self.core);
        let patch = patch.into_core_patch()?;
        run_blocking(move || core.settings_update(&patch).map(Into::into)).await
    }

    pub async fn settings_reset(&self) -> Result<FfiSettingsSnapshot, CoreError> {
        let core = Arc::clone(&self.core);
        run_blocking(move || core.settings_reset().map(Into::into)).await
    }

    pub async fn pick_credentials_file(
        &self,
        file_path: Option<String>,
        validate: Option<CredentialProfile>,
    ) -> Result<PickFileResponse, CoreError> {
        let core = Arc::clone(&self.core);
        run_blocking(move || core.pick_credentials_file(file_path, validate)).await
    }

    pub async fn secrets_set(
        &self,
        request: FfiSecretsSetRequest,
    ) -> Result<SecretsSetResponse, CoreError> {
        let core = Arc::clone(&self.core);
        run_blocking(move || core.secrets_set(&request.into())).await
    }

    pub async fn secrets_test(
        &self,
        request: FfiSecretsTestRequest,
    ) -> Result<SecretsTestResponse, CoreError> {
        let core = Arc::clone(&self.core);
        run_blocking(move || core.secrets_test(&request.into())).await
    }

    pub async fn history_add(
        &self,
        request: FfiHistoryAddRequest,
    ) -> Result<Option<FfiHistoryEntry>, CoreError> {
        let core = Arc::clone(&self.core);
        run_blocking(move || {
            core.history_add(&request.into())
                .map(|entry| entry.map(Into::into))
        })
        .await
    }

    pub async fn history_list(
        &self,
        request: FfiHistoryListRequest,
    ) -> Result<Vec<FfiHistoryEntry>, CoreError> {
        let core = Arc::clone(&self.core);
        run_blocking(move || {
            Ok(core
                .history_list(&request.into())?
                .into_iter()
                .map(Into::into)
                .collect())
        })
        .await
    }

    pub async fn history_search(
        &self,
        request: FfiHistorySearchRequest,
    ) -> Result<Vec<FfiHistoryEntry>, CoreError> {
        let core = Arc::clone(&self.core);
        run_blocking(move || {
            Ok(core
                .history_search(&request.into())?
                .into_iter()
                .map(Into::into)
                .collect())
        })
        .await
    }

    pub async fn history_delete(&self, request: FfiHistoryDeleteRequest) -> Result<(), CoreError> {
        let core = Arc::clone(&self.core);
        run_blocking(move || core.history_delete(&request.into())).await
    }

    pub async fn history_clear(&self) -> Result<(), CoreError> {
        let core = Arc::clone(&self.core);
        run_blocking(move || core.history_clear()).await
    }

    pub async fn history_toggle(&self, request: FfiHistoryToggleRequest) -> Result<(), CoreError> {
        let core = Arc::clone(&self.core);
        run_blocking(move || core.history_toggle(&request.into())).await
    }

    pub async fn provider_switch(
        &self,
        request: FfiProviderSwitchRequest,
    ) -> Result<ProviderSwitchResponse, CoreError> {
        self.core.provider_switch(&request.into()).await
    }

    pub async fn language_list(
        &self,
        request: FfiLanguageListRequest,
    ) -> Result<Vec<Language>, CoreError> {
        self.core.language_list(&request.into()).await
    }

    pub async fn translate(
        &self,
        input: FfiTranslationInput,
    ) -> Result<Option<FfiTranslationOutput>, CoreError> {
        self.core
            .translate(&input.into())
            .await
            .map(|output| output.map(Into::into))
    }

    pub async fn detect(&self, text: String) -> Result<FfiLanguageDetectionResult, CoreError> {
        self.core.detect(text).await.map(Into::into)
    }
}
