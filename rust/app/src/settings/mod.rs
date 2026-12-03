#![allow(clippy::module_name_repetitions)]

mod accelerator;
mod defaults;
mod fields;
mod legacy_key;
mod load;
mod nested;
mod patch;
mod pick_file;
mod slices;
mod store;
pub(crate) mod url;
mod write_block;

pub use crate::deps::{Clock, DataDir, PathDataDir};
pub use accelerator::SettingsPlatform;
pub use pick_file::pick_credentials_file;
pub use store::SettingsStore;
pub use write_block::{SettingsWriteBlock, SettingsWriteReason, block_texts};
