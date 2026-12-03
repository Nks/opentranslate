use std::fs;
use std::io::ErrorKind;
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde_json::Value;

use crate::data_file::{set_aside, write_private};
use crate::deps::{Clock, DataDir};
use crate::error::{CoreError, ErrorParts};
use crate::settings::accelerator::SettingsPlatform;
use crate::settings::defaults::SETTINGS_FILE_NAME;
use crate::settings::load::{file_from_root, newer_schema_version, parse_root};
use crate::settings::patch::Update;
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
        snapshot_of(&state.file)
    }

    #[must_use]
    pub fn settings_write_block(&self) -> Option<SettingsWriteBlock> {
        self.lock_state().block.clone()
    }

    #[allow(clippy::missing_errors_doc)]
    pub fn settings_update(&self, patch: &SettingsPatch) -> Result<SettingsSnapshot, CoreError> {
        let mut state = self.lock_state();
        self.ensure_writable_locked(&mut state)?;
        let update = Update::parse(patch, self.platform)?;
        let mut file = state.file.clone();
        update.apply(&mut file);
        self.write_settings_file(&file)?;
        state.file = file;
        let mut snapshot = snapshot_of(&state.file)?;
        update.graft_unknown(&mut snapshot);
        Ok(snapshot)
    }

    #[allow(clippy::missing_errors_doc)]
    pub fn settings_reset(&self) -> Result<SettingsSnapshot, CoreError> {
        let mut state = self.lock_state();
        self.ensure_writable_locked(&mut state)?;
        let file = SettingsFile::default();
        self.write_settings_file(&file)?;
        state.file = file;
        snapshot_of(&state.file)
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
        let Some(root) = parse_root(&bytes) else {
            state.file = SettingsFile::default();
            state.block = set_aside(&target, &self.clock.now_iso())
                .err()
                .map(|err| unreadable_block(&target, &err));
            return;
        };
        let newer = newer_schema_version(&root).map(|version| (version, target.clone()));
        state.file = file_from_root(&root, self.platform);
        state.block = newer.map(|(version, path)| newer_version_block(&path, version));
    }

    fn write_settings_file(&self, file: &SettingsFile) -> Result<(), CoreError> {
        let dir = self.data_dir.root();
        fs::create_dir_all(dir).map_err(|err| io_error(&err))?;
        let target = self.data_dir.resolve(SETTINGS_FILE_NAME);
        let data = serde_json::to_string_pretty(file).map_err(|err| serialize_error(&err))?;
        write_private(&target, data.as_bytes()).map_err(|err| io_error(&err))
    }
}

fn snapshot_of(file: &SettingsFile) -> Result<SettingsSnapshot, CoreError> {
    let providers = serde_json::to_value(&file.providers).map_err(|err| serialize_error(&err))?;
    let Value::Object(providers) = providers else {
        return Err(serialize_error_text(
            "provider settings did not serialize to an object",
        ));
    };
    Ok(SettingsSnapshot {
        app: file.app.clone(),
        providers,
    })
}

fn io_error(err: &std::io::Error) -> CoreError {
    let message = err.to_string();
    CoreError::Unknown(ErrorParts::with_detail("Error", &message, "", &message))
}

fn serialize_error(err: &serde_json::Error) -> CoreError {
    serialize_error_text(&err.to_string())
}

fn serialize_error_text(message: &str) -> CoreError {
    CoreError::Unknown(ErrorParts::with_detail("Error", message, "", message))
}
