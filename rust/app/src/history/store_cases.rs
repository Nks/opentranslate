#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;

use crate::history::store::HistoryStore;
use crate::types::history::{HistoryAddRequest, HistoryListRequest};

fn mode_of(path: &std::path::Path) -> u32 {
    std::fs::metadata(path).expect("stat").permissions().mode() & 0o777
}

fn add_request() -> HistoryAddRequest {
    HistoryAddRequest {
        source_text: "hello".to_owned(),
        translated_text: "hallo".to_owned(),
        source_language_code: "en".to_owned(),
        target_language_code: "de".to_owned(),
        provider: "fake".to_owned(),
    }
}

#[test]
fn an_opened_database_with_its_wal_and_shm_files_is_owner_only() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db = dir.path().join("history.db");
    let store = HistoryStore::open(&db).expect("store opens");
    store
        .insert("row-1", "2024-01-01T00:00:00.000Z", &add_request())
        .expect("insert lands");
    assert_eq!(mode_of(&db), 0o600);
    assert_eq!(mode_of(&dir.path().join("history.db-wal")), 0o600);
    assert_eq!(mode_of(&dir.path().join("history.db-shm")), 0o600);
}

#[test]
fn reopening_tightens_a_widened_database_and_keeps_its_rows() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db = dir.path().join("history.db");
    {
        let store = HistoryStore::open(&db).expect("first open");
        store
            .insert("row-1", "2024-01-01T00:00:00.000Z", &add_request())
            .expect("seed row lands");
    }
    std::fs::set_permissions(&db, std::fs::Permissions::from_mode(0o644)).expect("widen the file");
    let store = HistoryStore::open(&db).expect("reopen");
    assert_eq!(mode_of(&db), 0o600);
    let rows = store
        .list(&HistoryListRequest::default())
        .expect("list answers");
    assert_eq!(rows.len(), 1);
}

fn process_runs_as_root() -> bool {
    std::process::Command::new("id")
        .arg("-u")
        .output()
        .is_ok_and(|finished| String::from_utf8_lossy(&finished.stdout).trim() == "0")
}

#[test]
fn a_widened_database_behind_a_folder_that_refuses_search_reports_the_open_failure_as_an_unprivileged_user()
 {
    if process_runs_as_root() {
        eprintln!(
            "skipped: root ignores the folder search refusal this test needs to deny permissions"
        );
        return;
    }
    let dir = tempfile::tempdir().expect("tempdir");
    let sealed = dir.path().join("sealed");
    std::fs::create_dir(&sealed).expect("sealed folder");
    let db = sealed.join("history.db");
    std::fs::write(&db, b"database bytes").expect("seed database");
    std::fs::set_permissions(&db, std::fs::Permissions::from_mode(0o644)).expect("widen the file");
    std::fs::set_permissions(&sealed, std::fs::Permissions::from_mode(0o400))
        .expect("close the folder to search");
    let outcome = HistoryStore::open(&db);
    std::fs::set_permissions(&sealed, std::fs::Permissions::from_mode(0o700))
        .expect("open the folder again for cleanup");
    let Err(error) = outcome else {
        panic!("a widened database behind a search-refused folder cannot be made private");
    };
    assert_eq!(error.category_id(), "internal_app_error");
    assert!(
        error.message().contains("Permission denied"),
        "the open must report the denied permission handling: {}",
        error.message()
    );
}

#[test]
fn a_symlink_at_the_database_path_is_refused_and_its_target_is_untouched() {
    let dir = tempfile::tempdir().expect("tempdir");
    let target = dir.path().join("elsewhere.db");
    std::fs::write(&target, b"someone else's bytes").expect("seed target");
    std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o644))
        .expect("widen the target");
    let db = dir.path().join("history.db");
    std::os::unix::fs::symlink(&target, &db).expect("link at the database path");
    let Err(error) = HistoryStore::open(&db) else {
        panic!("a symlink must not become the history database");
    };
    assert_eq!(error.category_id(), "internal_app_error");
    assert_eq!(mode_of(&target), 0o644);
    assert_eq!(
        std::fs::read(&target).expect("target bytes"),
        b"someone else's bytes"
    );
}

#[test]
fn a_directory_at_the_database_path_is_refused_and_keeps_its_mode() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db = dir.path().join("history.db");
    std::fs::create_dir(&db).expect("directory at the database path");
    std::fs::set_permissions(&db, std::fs::Permissions::from_mode(0o755)).expect("wide directory");
    let Err(error) = HistoryStore::open(&db) else {
        panic!("a directory must not become the history database");
    };
    assert_eq!(error.category_id(), "internal_app_error");
    assert_eq!(mode_of(&db), 0o755);
}
