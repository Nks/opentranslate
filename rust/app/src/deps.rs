use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::time::Duration;

pub trait Clock: Send + Sync {
    fn now_ms(&self) -> i64;
    fn now_iso(&self) -> String;
}

pub trait IdSource: Send + Sync {
    fn uuid_v4(&self) -> String;
}

pub trait Sleeper: Send + Sync {
    fn sleep(&self, duration: Duration) -> Pin<Box<dyn Future<Output = ()> + Send + '_>>;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct TokioSleeper;

impl Sleeper for TokioSleeper {
    fn sleep(&self, duration: Duration) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(tokio::time::sleep(duration))
    }
}

pub trait DataDir: Send + Sync {
    fn root(&self) -> PathBuf;
    fn resolve(&self, name: &str) -> PathBuf;
}

pub struct PathDataDir {
    root: PathBuf,
}

impl PathDataDir {
    #[must_use]
    pub fn new(root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
        }
    }
}

impl DataDir for PathDataDir {
    fn root(&self) -> PathBuf {
        self.root.clone()
    }

    fn resolve(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }
}

#[cfg_attr(feature = "ffi", uniffi::export(rust, foreign))]
pub trait QuickTranslateEvents: Send + Sync {
    fn on_quick_translate_text(&self, text: String);
}

#[cfg_attr(feature = "ffi", uniffi::export(rust, foreign))]
pub trait CoreEvents: Send + Sync {
    fn apply_shortcuts(&self, accelerator: String, enabled: bool);

    fn apply_tray(&self, show_tray: bool);

    fn apply_close_behavior(&self, behavior: String);
}

#[cfg_attr(feature = "ffi", uniffi::export(rust, foreign))]
pub trait Clipboard: Send + Sync {
    fn read_text(&self) -> String;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct NoopCoreEvents;

impl CoreEvents for NoopCoreEvents {
    fn apply_shortcuts(&self, _accelerator: String, _enabled: bool) {}

    fn apply_tray(&self, _show_tray: bool) {}

    fn apply_close_behavior(&self, _behavior: String) {}
}

impl QuickTranslateEvents for NoopCoreEvents {
    fn on_quick_translate_text(&self, _text: String) {}
}
