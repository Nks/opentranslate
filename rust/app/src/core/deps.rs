use std::path::PathBuf;
use std::sync::Arc;

use crate::deps::{Clock, CoreEvents, DataDir, IdSource};
use crate::secrets::SecretsVault;
use crate::settings::SettingsPlatform;

/// The single injected dependency set `Core` is built from (CONTRACT
/// section 8). The vault arrives constructed so the caller's clock instance
/// can be the one already stamped into it.
pub struct CoreDeps {
    pub clock: Arc<dyn Clock>,
    pub ids: Arc<dyn IdSource>,
    pub data_dir: Arc<dyn DataDir>,
    pub vault: SecretsVault,
    pub platform: SettingsPlatform,
    pub events: Arc<dyn CoreEvents>,
}

pub(crate) struct SharedClock(pub(crate) Arc<dyn Clock>);

impl Clock for SharedClock {
    fn now_ms(&self) -> i64 {
        self.0.now_ms()
    }

    fn now_iso(&self) -> String {
        self.0.now_iso()
    }
}

pub(crate) struct SharedDataDir(pub(crate) Arc<dyn DataDir>);

impl DataDir for SharedDataDir {
    fn root(&self) -> PathBuf {
        self.0.root()
    }

    fn resolve(&self, name: &str) -> PathBuf {
        self.0.resolve(name)
    }
}
