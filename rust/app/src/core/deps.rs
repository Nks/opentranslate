use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use crate::deps::{Clock, CoreEvents, DataDir, IdSource, Sleeper};
use crate::http::BoxFuture;
use crate::providers::Sleeper as AdapterSleeperTrait;
use crate::secrets::SecretsVault;
use crate::settings::SettingsPlatform;

/// The single injected dependency set `Core` is built from (CONTRACT
/// section 8). The vault arrives constructed so the caller's clock instance
/// can be the one already stamped into it. It carries no endpoint override;
/// `Core::new` uses today's URLs.
pub struct CoreDeps {
    pub clock: Arc<dyn Clock>,
    pub ids: Arc<dyn IdSource>,
    pub data_dir: Arc<dyn DataDir>,
    pub vault: SecretsVault,
    pub platform: SettingsPlatform,
    pub events: Arc<dyn CoreEvents>,
    pub sleeper: Arc<dyn Sleeper>,
}

/// The endpoint overrides `Core::new_with_endpoints` accepts: they replace
/// the two provider constants only for the parity harness (CONTRACT
/// section 8). The type exists only under the `parity-harness` feature,
/// which no UI build enables.
#[cfg(feature = "parity-harness")]
#[derive(Default)]
pub struct CoreEndpoints {
    pub api_base_url_override: Option<String>,
    pub token_url_override: Option<String>,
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

pub(crate) struct AdapterSleeper(pub(crate) Arc<dyn Sleeper>);

impl AdapterSleeperTrait for AdapterSleeper {
    fn sleep(&self, duration: Duration) -> BoxFuture<'_, ()> {
        self.0.sleep(duration)
    }
}
