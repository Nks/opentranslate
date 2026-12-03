use std::fs;
use std::io::ErrorKind;
use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::data_file::{ensure_private_dir, set_aside, write_private};
use crate::deps::{Clock, DataDir};
use crate::error::CoreError;
use crate::settings::accelerator::SettingsPlatform;
use crate::settings::defaults::SETTINGS_FILE_NAME;
use crate::settings::legacy_key;
use crate::settings::load::{file_from_root, newer_schema_version, parse_root};
use crate::settings::patch;
use crate::settings::write_block::SettingsWriteBlock;
use crate::settings::write_block::{block_error, newer_version_block, unreadable_block};
use crate::types::settings::{SettingsFile, SettingsPatch, SettingsSnapshot};

struct StoreState {
    file: SettingsFile,
    block: Option<SettingsWriteBlock>,
}

pub struct SettingsStore {
    data_dir: Box<dyn DataDir>,
    clock: Box<dyn Clock>,
    platform: SettingsPlatform,
    state: Mutex<StoreState>,
}

impl SettingsStore {
    #[must_use]
    pub fn new(
        data_dir: Box<dyn DataDir>,
        clock: Box<dyn Clock>,
        platform: SettingsPlatform,
    ) -> Self {
        Self {
            data_dir,
            clock,
            platform,
            state: Mutex::new(StoreState {
                file: SettingsFile::default(),
                block: None,
            }),
        }
    }

    #[allow(clippy::missing_errors_doc)]
    pub fn settings_get(&self) -> Result<SettingsSnapshot, CoreError> {
        let mut state = self.lock_state();
        self.load_locked(&mut state);
        Ok(snapshot_of(&state.file))
    }

    #[must_use]
    pub fn settings_write_block(&self) -> Option<SettingsWriteBlock> {
        self.lock_state().block.clone()
    }

    #[allow(clippy::missing_errors_doc)]
    pub fn settings_update(&self, patch: &SettingsPatch) -> Result<SettingsSnapshot, CoreError> {
        let mut state = self.lock_state();
        self.ensure_writable_locked(&mut state)?;
        let mut file = state.file.clone();
        patch::apply(patch, &mut file, self.platform)?;
        self.write_settings_file(&file)?;
        state.file = file;
        Ok(snapshot_of(&state.file))
    }

    #[allow(clippy::missing_errors_doc)]
    pub fn settings_reset(&self) -> Result<SettingsSnapshot, CoreError> {
        let mut state = self.lock_state();
        self.ensure_writable_locked(&mut state)?;
        let file = SettingsFile::default();
        self.write_settings_file(&file)?;
        state.file = file;
        Ok(snapshot_of(&state.file))
    }

    fn ensure_writable_locked(&self, state: &mut StoreState) -> Result<(), CoreError> {
        self.load_locked(state);
        if let Some(block) = &state.block {
            return Err(block_error(block));
        }
        Ok(())
    }

    fn lock_state(&self) -> MutexGuard<'_, StoreState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn load_locked(&self, state: &mut StoreState) {
        let target = self.data_dir.resolve(SETTINGS_FILE_NAME);
        let bytes = match fs::read(&target) {
            Ok(bytes) => bytes,
            Err(err) if err.kind() == ErrorKind::NotFound => {
                state.file = SettingsFile::default();
                state.block = None;
                return;
            }
            Err(err) => {
                state.file = SettingsFile::default();
                state.block = Some(unreadable_block(&target, &err));
                return;
            }
        };
        let Some(mut root) = parse_root(&bytes) else {
            state.file = SettingsFile::default();
            state.block = set_aside(&target, &self.clock.now_iso())
                .err()
                .map(|err| unreadable_block(&target, &err));
            return;
        };
        let block =
            newer_schema_version(&root).map(|version| newer_version_block(&target, version));
        let swept = block.is_none() && legacy_key::strip_legacy_api_keys(&mut root);
        state.file = file_from_root(&root, self.platform);
        state.block = if swept {
            legacy_key::write_without_legacy_api_keys(&target, &root)
                .err()
                .map(|err| unreadable_block(&target, &err))
        } else {
            block
        };
    }

    fn write_settings_file(&self, file: &SettingsFile) -> Result<(), CoreError> {
        let dir = self.data_dir.root();
        ensure_private_dir(&dir).map_err(|err| io_error(&err))?;
        let target = self.data_dir.resolve(SETTINGS_FILE_NAME);
        let data = serde_json::to_string_pretty(file).map_err(|err| serialize_error(&err))?;
        write_private(&target, data.as_bytes()).map_err(|err| io_error(&err))
    }
}

fn snapshot_of(file: &SettingsFile) -> SettingsSnapshot {
    SettingsSnapshot {
        app: file.app.clone(),
        providers: file.providers.clone(),
    }
}

fn io_error(err: &std::io::Error) -> CoreError {
    CoreError::InternalAppError {
        message: err.to_string(),
    }
}

fn serialize_error(err: &serde_json::Error) -> CoreError {
    CoreError::InternalAppError {
        message: err.to_string(),
    }
}
