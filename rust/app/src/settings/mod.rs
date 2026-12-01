//! Settings store and its channels: `settings:get`, `settings:update`,
//! `settings:reset`, and the post-dialog half of `settings:pick-file`.

#![allow(clippy::module_name_repetitions)]

mod accelerator;
mod defaults;
mod fields;
mod merge;
mod migrate;
mod patch_gate;
mod pick_file;
mod req;
mod schema;
mod slices;
mod store;
mod url;
mod write_block;
mod zod;

pub use crate::deps::{Clock, DataDir, PathDataDir};
pub use accelerator::SettingsPlatform;
pub use pick_file::pick_credentials_file;
pub use store::SettingsStore;
pub use write_block::{SettingsWriteBlock, SettingsWriteReason, block_texts};
