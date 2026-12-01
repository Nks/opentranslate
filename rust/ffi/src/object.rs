#![allow(
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::needless_pass_by_value
)]

use std::path::Path;
use std::sync::Arc;

use opentranslate_core::CloseDecision;
use opentranslate_core::Core;
use opentranslate_core::deps::CoreEvents;
use opentranslate_core::error::CoreError;
use opentranslate_core::types::documents::{
    DocumentPickResponse, DocumentStatus, DocumentTranslateRequest, DocumentTranslateResponse,
};
use opentranslate_core::types::languages::Language;
use opentranslate_core::types::providers::{
    LanguageListRequest, ProviderSwitchRequest, ProviderSwitchResponse,
};
use opentranslate_core::types::secrets::{SecretsSetResponse, SecretsTestResponse};
use opentranslate_core::types::settings::CredentialProfile;
use opentranslate_core::types::settings::PickFileResponse;
use opentranslate_core::types::translation::TranslationInput;

use crate::deps::build_core;
#[cfg(feature = "test-vault")]
use crate::deps::build_core_with_test_vault;
use crate::records::{
    FfiDocumentTranslateRequest, FfiHistoryAddRequest, FfiHistoryDeleteRequest, FfiHistoryEntry,
    FfiHistoryListRequest, FfiHistorySearchRequest, FfiHistoryToggleRequest,
    FfiLanguageDetectionResult, FfiLanguageListRequest, FfiProviderDescriptorDto,
    FfiProviderSwitchRequest, FfiSecretsSetRequest, FfiSecretsTestRequest, FfiSettingsPatch,
    FfiSettingsSnapshot, FfiSettingsWriteBlock, FfiTranslationInput, FfiTranslationOutput,
};
use crate::runtime::{run_blocking, spawn_core};

#[derive(uniffi::Object)]
pub struct CoreObject {
    pub(crate) core: Arc<Core>,
}

#[uniffi::export]
impl CoreObject {
    /// Builds the core over the OS vault for a UI. `events` is the
    /// `CoreEvents` callback interface: the core fires its events while it
    /// holds the settings-write lock, so implementations return at once and
    /// never call back into this object from inside a callback (CONTRACT
    /// section 7, callback rule).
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

    /// `document:reveal`: the last successful translate output path for the
    /// UI to reveal; touches no file.
    ///
    /// # Errors
    /// `internal_app_error` when no translate has succeeded yet.
    pub fn document_reveal_target(&self) -> Result<String, CoreError> {
        self.core.document_reveal_target()
    }

    /// Current read-only reason for the settings window to show when it
    /// opens; `None` while the settings store can write (S21). Reflects the
    /// last settings read; a UI reads its settings before asking.
    #[must_use]
    pub fn settings_write_block(&self) -> Option<FfiSettingsWriteBlock> {
        self.core.settings_write_block().map(Into::into)
    }

    /// The main-window close verdict for the close behavior last applied
    /// from a settings write or reset; answers from memory, touching no
    /// file. The UI acts on `Ask` with its own dialog.
    #[must_use]
    pub fn window_close_decision(&self, is_quitting: bool, tray_active: bool) -> CloseDecision {
        self.core.window_close_decision(is_quitting, tray_active)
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
        let core = Arc::clone(&self.core);
        let request: ProviderSwitchRequest = request.into();
        spawn_core(async move { core.provider_switch(&request).await }).await
    }

    pub async fn language_list(
        &self,
        request: FfiLanguageListRequest,
    ) -> Result<Vec<Language>, CoreError> {
        let core = Arc::clone(&self.core);
        let request: LanguageListRequest = request.into();
        spawn_core(async move { core.language_list(&request).await }).await
    }

    pub async fn translate(
        &self,
        input: FfiTranslationInput,
    ) -> Result<Option<FfiTranslationOutput>, CoreError> {
        let core = Arc::clone(&self.core);
        let input: TranslationInput = input.into();
        spawn_core(async move {
            core.translate(&input)
                .await
                .map(|output| output.map(Into::into))
        })
        .await
    }

    pub async fn detect(&self, text: String) -> Result<FfiLanguageDetectionResult, CoreError> {
        let core = Arc::clone(&self.core);
        spawn_core(async move { core.detect(text).await.map(Into::into) }).await
    }

    pub async fn document_status(&self) -> Result<DocumentStatus, CoreError> {
        let core = Arc::clone(&self.core);
        spawn_core(async move { core.document_status().await }).await
    }

    pub async fn document_select(
        &self,
        file_path: String,
    ) -> Result<DocumentPickResponse, CoreError> {
        let core = Arc::clone(&self.core);
        spawn_core(async move { core.document_select(file_path).await }).await
    }

    pub async fn document_drop(
        &self,
        file_path: String,
    ) -> Result<DocumentPickResponse, CoreError> {
        let core = Arc::clone(&self.core);
        spawn_core(async move { core.document_drop(file_path).await }).await
    }

    pub async fn document_translate(
        &self,
        request: FfiDocumentTranslateRequest,
    ) -> Result<DocumentTranslateResponse, CoreError> {
        let core = Arc::clone(&self.core);
        let request: DocumentTranslateRequest = request.into();
        spawn_core(async move { core.document_translate(&request).await }).await
    }
}
