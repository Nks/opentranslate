use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

const HARNESS_PREFIX: &str = "translator-rn-merge-hprov-harness-";

fn leftovers(root: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(root)
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with(HARNESS_PREFIX))
        .collect();
    names.sort();
    names
}

fn harness_in(root: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_opentranslate-harness"));
    command.env("TMPDIR", root).stdin(Stdio::null());
    command
}

#[test]
fn announce_failure_exits_one_and_removes_the_temp_directory() {
    let root = tempfile::tempdir().unwrap();
    let full_device = fs::OpenOptions::new()
        .write(true)
        .open("/dev/full")
        .unwrap();
    let status = harness_in(root.path())
        .stdout(Stdio::null())
        .stderr(Stdio::from(full_device))
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(1));
    assert_eq!(leftovers(root.path()), Vec::<String>::new());
}

#[test]
fn clean_exit_removes_the_temp_directory() {
    let root = tempfile::tempdir().unwrap();
    let status = harness_in(root.path())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(0));
    assert_eq!(leftovers(root.path()), Vec::<String>::new());
}
