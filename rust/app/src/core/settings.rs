use std::sync::MutexGuard;
use std::sync::PoisonError;

use crate::core::Core;
use crate::core::events;
use crate::error::CoreError;
use crate::history::SettingsStore as HistorySettings;
use crate::settings::{SettingsStore, SettingsWriteBlock, pick_credentials_file};
use crate::types::settings::{
    CredentialProfile, PickFileResponse, SettingsPatch, SettingsSnapshot,
};

impl HistorySettings for SettingsStore {
    fn load(&self) -> Result<SettingsSnapshot, CoreError> {
        self.settings_get()
    }

    fn save(&self, patch: &SettingsPatch) -> Result<(), CoreError> {
        self.settings_update(patch).map(|_| ())
    }
}

impl Core {
    fn lock_settings_write_order(&self) -> MutexGuard<'_, ()> {
        self.settings_write_order
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    pub fn settings_get(&self) -> Result<SettingsSnapshot, CoreError> {
        self.settings.settings_get()
    }

    pub fn settings_update(&self, patch: &SettingsPatch) -> Result<SettingsSnapshot, CoreError> {
        let _settings_write_order = self.lock_settings_write_order();
        let snapshot = self.settings.settings_update(patch)?;
        self.set_applied_close_behavior(snapshot.app.close_behavior);
        events::emit_settings_reapply(&self.events, &snapshot);
        Ok(snapshot)
    }

    pub fn settings_reset(&self) -> Result<SettingsSnapshot, CoreError> {
        let _settings_write_order = self.lock_settings_write_order();
        let snapshot = self.settings.settings_reset()?;
        self.set_applied_close_behavior(snapshot.app.close_behavior);
        events::emit_settings_reapply(&self.events, &snapshot);
        Ok(snapshot)
    }

    #[must_use]
    pub fn settings_write_block(&self) -> Option<SettingsWriteBlock> {
        self.settings.settings_write_block()
    }

    pub fn pick_credentials_file(
        &self,
        file_path: Option<String>,
        validate: Option<CredentialProfile>,
    ) -> Result<PickFileResponse, CoreError> {
        pick_credentials_file(file_path, validate)
    }
}
