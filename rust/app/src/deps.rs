use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::time::Duration;

/// Wall-clock seam; the harness pins it so `createdAt`, `lastUpdated` and
/// quarantine stamps stay reproducible across every service (CONTRACT
/// section 8).
pub trait Clock: Send + Sync {
    fn now_ms(&self) -> i64;
    fn now_iso(&self) -> String;
}

/// Id seam; the harness pins it so history row ids are reproducible.
pub trait IdSource: Send + Sync {
    fn uuid_v4(&self) -> String;
}

/// Retry-sleep seam the Google token client backs off with; the harness and
/// tests pin it so a token retry costs no wall time (CONTRACT section 8).
pub trait Sleeper: Send + Sync {
    fn sleep(&self, duration: Duration) -> Pin<Box<dyn Future<Output = ()> + Send + '_>>;
}

/// The production `Sleeper`: a tokio timer sleep.
#[derive(Clone, Copy, Debug, Default)]
pub struct TokioSleeper;

impl Sleeper for TokioSleeper {
    fn sleep(&self, duration: Duration) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(tokio::time::sleep(duration))
    }
}

/// Root directory for the files the core reads and writes (CONTRACT
/// section 8); the harness points it at a temp dir.
pub trait DataDir: Send + Sync {
    fn root(&self) -> PathBuf;
    fn resolve(&self, name: &str) -> PathBuf;
}

/// `DataDir` rooted at one directory.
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

/// The quick-translate text half of the core-to-UI callbacks (CONTRACT
/// section 7). `on_quick_translate_text` sits on this trait instead of
/// `CoreEvents` because `UniFFI` 0.33 rejects a default method body on an
/// exported callback trait, and making the method required there would
/// force new code into every existing `CoreEvents` implementer; a UI
/// implements it on its events object and registers that object once
/// through `Core::set_quick_translate_events`, exactly as it registers the
/// clipboard through `Core::set_clipboard`.
#[cfg_attr(feature = "ffi", uniffi::export(rust, foreign))]
pub trait QuickTranslateEvents: Send + Sync {
    /// Deliver the trimmed clipboard text a quick-translate read produced;
    /// the core emits it only from a chord's deferred `chord_clipboard_read`
    /// or from `quick_translate_now` (CONTRACT section 7, ADR-010). A chord
    /// delivers on the async context that awaits the read (the FFI bridge's
    /// runtime thread), `quick_translate_now` on the calling thread; under
    /// the callback rule the implementation returns at once.
    fn on_quick_translate_text(&self, text: String);
}

/// The core-to-UI callback interface (CONTRACT section 7); the settings-side
/// events fire after a successful `settings:update` or `settings:reset`
/// exactly as CONTRACT section 3 note 1 requires.
///
/// The core calls these methods while it holds its settings-write lock. A
/// callback must not call `settings_update` or `settings_reset` on the same
/// thread, because that would deadlock against the lock the core already
/// holds; hand the work off to another thread or queue instead.
#[cfg_attr(feature = "ffi", uniffi::export(rust, foreign))]
pub trait CoreEvents: Send + Sync {
    /// Re-register the quick-translate shortcut from the written settings.
    fn apply_shortcuts(&self, accelerator: String, enabled: bool);

    /// Re-apply the tray visibility from the written settings.
    fn apply_tray(&self, show_tray: bool);

    /// Re-apply the close behavior from the written settings.
    fn apply_close_behavior(&self, behavior: String);
}

/// The clipboard seam the quick-translate flow reads through (CONTRACT
/// section 7); the core calls `read_text` only after an explicit chord or
/// `quick_translate_now` (ADR-010). An implementation whose OS read fails
/// returns the empty string, which the core treats as an empty clipboard.
#[cfg_attr(feature = "ffi", uniffi::export(rust, foreign))]
pub trait Clipboard: Send + Sync {
    fn read_text(&self) -> String;
}

/// `CoreEvents` discarding every event, for callers without a UI attached.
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
