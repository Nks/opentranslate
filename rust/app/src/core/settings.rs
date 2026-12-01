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

    /// `settings:get`: the read-time-stripped snapshot; every read, parse, or
    /// validation failure falls back to defaults for this run.
    ///
    /// # Errors
    /// Propagates the settings service's failures unchanged.
    pub fn settings_get(&self) -> Result<SettingsSnapshot, CoreError> {
        self.settings.settings_get()
    }

    /// `settings:update`: validates and atomically writes the merged file,
    /// then emits the settings-side re-apply events (CONTRACT section 3
    /// note 1). A failed or blocked update emits nothing. The write and its
    /// emission hold the core's settings-write-order lock, so concurrent
    /// writers emit in the order their writes reached disk.
    ///
    /// # Errors
    /// The settings service's validation, write, and read-only-block errors,
    /// unchanged.
    pub fn settings_update(&self, patch: &SettingsPatch) -> Result<SettingsSnapshot, CoreError> {
        let _settings_write_order = self.lock_settings_write_order();
        let snapshot = self.settings.settings_update(patch)?;
        self.set_applied_close_behavior(snapshot.app.close_behavior);
        events::emit_settings_reapply(&self.events, &snapshot);
        Ok(snapshot)
    }

    /// `settings:reset`: defaults become current and are rewritten, then the
    /// re-apply events fire on them, serialized against `settings:update`
    /// through the same settings-write-order lock.
    ///
    /// # Errors
    /// The settings service's write and read-only-block errors, unchanged.
    pub fn settings_reset(&self) -> Result<SettingsSnapshot, CoreError> {
        let _settings_write_order = self.lock_settings_write_order();
        let snapshot = self.settings.settings_reset()?;
        self.set_applied_close_behavior(snapshot.app.close_behavior);
        events::emit_settings_reapply(&self.events, &snapshot);
        Ok(snapshot)
    }

    /// Current read-only reason for the UIs to display; `None` while the
    /// settings store can write.
    #[must_use]
    pub fn settings_write_block(&self) -> Option<SettingsWriteBlock> {
        self.settings.settings_write_block()
    }

    /// `settings:pick-file`, post-dialog half: the UI runs the native open
    /// dialog and passes the chosen path, or `None` for a cancel.
    ///
    /// # Errors
    /// Never fails: every file problem comes back in-band on `validation`.
    pub fn pick_credentials_file(
        &self,
        file_path: Option<String>,
        validate: Option<CredentialProfile>,
    ) -> Result<PickFileResponse, CoreError> {
        pick_credentials_file(file_path, validate)
    }
}
