use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

use crate::error::CoreError;
use crate::secrets::metadata::{MetadataEntries, MetadataEntry, MetadataFile};
use crate::secrets::tests::FixedClock;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "translator-rn-secrets-write-cases-ut-{}-{}",
        name,
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    dir
}

fn clock() -> Arc<FixedClock> {
    Arc::new(FixedClock::new(1_700_000_000_000))
}

fn file_over(dir: &Path) -> MetadataFile {
    MetadataFile::new(dir, clock())
}

fn entry(cipher: Option<&str>, last_updated: Option<&str>) -> MetadataEntry {
    MetadataEntry {
        cipher: cipher.map(str::to_owned),
        last_updated: last_updated.map(str::to_owned),
    }
}

fn entries(pairs: &[(&str, MetadataEntry)]) -> MetadataEntries {
    let mut map = MetadataEntries::new();
    for (key, value) in pairs {
        map.insert((*key).to_owned(), value.clone());
    }
    map
}

fn assert_cause_failure(error: &CoreError, base: &str, case: &str) {
    assert_eq!(error.category_id(), "unknown", "case: {case}");
    assert_eq!(error.error_name(), "Error", "case: {case}");
    assert_eq!(
        error.parts().app_text,
        error.parts().message,
        "case: {case}"
    );
    assert_eq!(error.parts().detail, None, "case: {case}");
    assert!(
        error
            .parts()
            .app_text
            .strip_prefix(&format!("{base}: "))
            .is_some_and(|cause| !cause.is_empty()),
        "case: {case}, text: {}",
        error.parts().app_text
    );
}

#[test]
fn persist_writes_pretty_two_space_bytes_without_trailing_newline() {
    let dir = scratch("bytes");
    let file = file_over(&dir);
    let written = entries(&[
        (
            "google",
            entry(Some("blob"), Some("2023-11-14T22:13:20.000Z")),
        ),
        (
            "libretranslate",
            entry(None, Some("2023-11-14T22:13:21.000Z")),
        ),
    ]);
    file.persist(&written).unwrap();
    let raw = fs::read_to_string(dir.join("secrets.json")).unwrap();
    let expected = "{\n  \"google\": {\n    \"cipher\": \"blob\",\n    \"lastUpdated\": \"2023-11-14T22:13:20.000Z\"\n  },\n  \"libretranslate\": {\n    \"lastUpdated\": \"2023-11-14T22:13:21.000Z\"\n  }\n}";
    assert_eq!(raw, expected);
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn persist_creates_missing_parent_directories() {
    let base = scratch("nested");
    let dir = base.join("deeper");
    let file = MetadataFile::new(&dir, clock());
    file.persist(&MetadataEntries::new()).unwrap();
    assert!(dir.join("secrets.json").exists());
    fs::remove_dir_all(&base).unwrap();
}

#[cfg(unix)]
#[test]
fn the_written_document_is_private_to_the_owner() {
    let dir = scratch("mode");
    let file = file_over(&dir);
    file.persist(&MetadataEntries::new()).unwrap();
    let mode = fs::metadata(dir.join("secrets.json"))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_failed_rename_keeps_the_old_document_whole_and_removes_the_temporary() {
    let dir = scratch("rename-blocked");
    fs::create_dir_all(&dir).unwrap();
    fs::create_dir(dir.join("secrets.json")).unwrap();
    fs::write(dir.join("secrets.json").join("blocker"), "kept").unwrap();
    let file = file_over(&dir);
    let error = file
        .persist(&entries(&[("google", entry(None, Some("t")))]))
        .unwrap_err();
    assert_cause_failure(&error, "The secrets file could not be written", "rename");
    assert_eq!(
        fs::read_to_string(dir.join("secrets.json").join("blocker")).unwrap(),
        "kept"
    );
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_blocked_directory_reports_a_plain_app_failure() {
    let base = scratch("mkdir-blocked");
    fs::create_dir_all(&base).unwrap();
    fs::write(base.join("settings-holder"), "x").unwrap();
    let file = MetadataFile::new(&base.join("settings-holder").join("nested"), clock());
    let error = file.persist(&MetadataEntries::new()).unwrap_err();
    assert_cause_failure(
        &error,
        "The secrets file could not be written",
        "blocked directory",
    );
    assert_eq!(
        fs::read_to_string(base.join("settings-holder")).unwrap(),
        "x"
    );
    assert!(!base.join("nested").exists());
    fs::remove_dir_all(&base).unwrap();
}
