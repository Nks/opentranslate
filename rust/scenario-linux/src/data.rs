use std::path::{Path, PathBuf};

const DATA_DIR: &str = "rust/scenarios";

#[must_use]
pub fn scenarios_dir(root: &Path) -> PathBuf {
    root.join(DATA_DIR)
}

#[must_use]
pub fn fixtures_dir(root: &Path) -> PathBuf {
    scenarios_dir(root).join("fixtures")
}

#[must_use]
pub fn results_dir(root: &Path) -> PathBuf {
    scenarios_dir(root).join("results")
}

#[cfg(test)]
#[must_use]
pub fn repository_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}
