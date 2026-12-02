use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};

use crate::teardown;

const TEMP_PREFIX: &str = "translator-scenario-linux-";

pub(crate) fn create_private_dir(path: &Path) -> std::io::Result<()> {
    std::fs::DirBuilder::new().mode(0o700).create(path)
}

#[must_use]
pub fn environ_has_tag(environ: &[u8], tag: &str) -> bool {
    let wanted = format!("OPENTRANSLATE_SCENARIO_TAG={tag}");
    environ
        .split(|byte| *byte == 0)
        .any(|entry| entry == wanted.as_bytes())
}

pub fn sweep_tagged_leftovers(tag: &str) {
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let name = entry.file_name();
        let Some(pid) = name.to_string_lossy().parse::<u32>().ok() else {
            continue;
        };
        let Ok(environ) = std::fs::read(entry.path().join("environ")) else {
            continue;
        };
        if !environ_has_tag(&environ, tag) {
            continue;
        }
        teardown::signal_pid_sync(pid, "KILL");
    }
}

fn remove_stale_run_dirs(current_pid: u32) {
    let Ok(entries) = std::fs::read_dir(std::env::temp_dir()) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let file_name = entry.file_name();
        let name_text = file_name.to_string_lossy();
        let Some(rest) = name_text.strip_prefix(TEMP_PREFIX) else {
            continue;
        };
        let Ok(pid) = rest.parse::<u32>() else {
            continue;
        };
        if pid == current_pid || teardown::proc_alive(pid) {
            continue;
        }
        sweep_tagged_leftovers(&name_text);
        let _ = std::fs::remove_dir_all(entry.path());
    }
}

#[derive(Debug)]
pub struct TempRunDir {
    path: PathBuf,
}

impl TempRunDir {
    pub fn new() -> Result<Self, String> {
        remove_stale_run_dirs(std::process::id());
        let path = std::env::temp_dir().join(format!("{TEMP_PREFIX}{}", std::process::id()));
        create_private_dir(&path).map_err(|error| {
            if error.kind() == std::io::ErrorKind::AlreadyExists {
                return format!(
                    "run temp dir {} already exists; refusing to reuse it",
                    path.display()
                );
            }
            format!("cannot create run temp dir: {error}")
        })?;
        Ok(Self { path })
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    #[must_use]
    pub fn tag(&self) -> String {
        self.path
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
    }
}

impl Drop for TempRunDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

#[cfg(test)]
mod tests {
    use super::{TempRunDir, create_private_dir, environ_has_tag, remove_stale_run_dirs};
    use crate::teardown;
    use std::os::unix::fs::PermissionsExt;

    fn dir_mode(path: &std::path::Path) -> u32 {
        std::fs::metadata(path)
            .expect("metadata")
            .permissions()
            .mode()
            & 0o777
    }

    #[test]
    fn environ_tag_match_is_exact() {
        let env = b"PATH=/usr/bin\0OPENTRANSLATE_SCENARIO_TAG=translator-scenario-linux-42\0";
        assert!(environ_has_tag(env, "translator-scenario-linux-42"));
        assert!(!environ_has_tag(env, "translator-scenario-linux-43"));
        assert!(!environ_has_tag(b"PATH=/x\0", "anything"));
    }

    #[test]
    fn create_private_dir_is_0700_and_refuses_existing_path() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let probe = std::env::temp_dir().join(format!(
            "translator-scenario-linux-probe-{}-{nanos}",
            std::process::id()
        ));
        create_private_dir(&probe).expect("first create");
        assert_eq!(dir_mode(&probe), 0o700);
        let error = create_private_dir(&probe).expect_err("existing path refused");
        assert_eq!(error.kind(), std::io::ErrorKind::AlreadyExists);
        std::fs::remove_dir(&probe).expect("clean probe");
    }

    #[test]
    fn temp_run_dir_is_private_named_by_pid_and_refuses_existing_path() {
        let dir = TempRunDir::new().expect("temp dir");
        let path = dir.path().to_path_buf();
        let name = path
            .file_name()
            .map(|value| value.to_string_lossy().into_owned());
        assert_eq!(
            name,
            Some(format!("translator-scenario-linux-{}", std::process::id()))
        );
        assert!(path.starts_with(std::env::temp_dir()));
        assert_eq!(dir_mode(&path), 0o700);
        drop(dir);
        assert!(!path.exists());
        std::fs::create_dir(&path).expect("pre-existing path");
        let error = TempRunDir::new().expect_err("pre-existing path must be refused");
        assert!(error.contains("already exists"), "{error}");
        std::fs::remove_dir(&path).expect("clean pre-existing");
    }

    #[test]
    fn stale_sweep_removes_dead_pid_dirs_and_keeps_live_ones() {
        let dead = std::env::temp_dir().join(format!("translator-scenario-linux-{}", u32::MAX));
        let live = std::env::temp_dir().join("translator-scenario-linux-1");
        std::fs::create_dir_all(&dead).expect("dead dir");
        std::fs::create_dir_all(&live).expect("live dir");
        remove_stale_run_dirs(std::process::id());
        assert!(!dead.exists());
        assert!(teardown::proc_alive(1));
        assert!(live.exists());
        std::fs::remove_dir_all(&live).expect("cleanup live dir");
    }
}
