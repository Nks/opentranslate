use std::path::{Path, PathBuf};

/// Wall-clock source for deterministic runs (CONTRACT section 8).
pub trait Clock: Send + Sync {
    fn now_ms(&self) -> i64;
    fn now_iso(&self) -> String;
}

/// Root directory for the files the core reads and writes (CONTRACT section 8).
pub trait DataDir: Send + Sync {
    fn resolve(&self, name: &str) -> PathBuf;
}

/// `DataDir` rooted at one directory; the harness points it at a temp dir.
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
    fn resolve(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }
}
