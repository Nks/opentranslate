use std::path::{Path, PathBuf};

use crate::teardown;

const TEMP_PREFIX: &str = "translator-scenario-linux-";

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

pub struct TempRunDir {
    path: PathBuf,
}

impl TempRunDir {
    pub fn new() -> Result<Self, String> {
        remove_stale_run_dirs(std::process::id());
        let path = std::env::temp_dir().join(format!("{TEMP_PREFIX}{}", std::process::id()));
        std::fs::create_dir_all(&path)
            .map_err(|error| format!("cannot create run temp dir: {error}"))?;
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
    use super::{TempRunDir, environ_has_tag, remove_stale_run_dirs};
    use crate::teardown;

    #[test]
    fn environ_tag_match_is_exact() {
        let env = b"PATH=/usr/bin\0OPENTRANSLATE_SCENARIO_TAG=translator-scenario-linux-42\0";
        assert!(environ_has_tag(env, "translator-scenario-linux-42"));
        assert!(!environ_has_tag(env, "translator-scenario-linux-43"));
        assert!(!environ_has_tag(b"PATH=/x\0", "anything"));
    }

    #[test]
    fn temp_run_dir_is_named_by_pid_under_system_temp_and_removed_on_drop() {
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
        assert!(path.is_dir());
        drop(dir);
        assert!(!path.exists());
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
