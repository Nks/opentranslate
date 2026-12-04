use std::path::{Path, PathBuf};

const DATA_DIR: &str = "rust/scenarios";

pub struct MissingScenarioGroup {
    pub path: PathBuf,
}

impl std::fmt::Display for MissingScenarioGroup {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "scenario group file is missing: {} (the default root is the working directory, pass --root <repository directory>)",
            self.path.display()
        )
    }
}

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

#[cfg(test)]
mod tests {
    use super::MissingScenarioGroup;
    use std::path::Path;

    #[test]
    fn missing_scenario_group_names_the_path_it_looked_for() {
        let error = MissingScenarioGroup {
            path: Path::new("/repo/rust/scenarios/main.json").to_path_buf(),
        };
        let message = error.to_string();
        assert!(
            message.contains("/repo/rust/scenarios/main.json"),
            "{message}"
        );
    }
}
