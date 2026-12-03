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

#[test]
fn a_denied_permission_change_reports_the_history_open_failure() {
    let dir = tempfile::tempdir().expect("tempdir");
    let sealed = dir.path().join("sealed");
    std::fs::create_dir(&sealed).expect("sealed folder");
    std::fs::set_permissions(&sealed, std::fs::Permissions::from_mode(0o500))
        .expect("close the folder to writes");
    let Err(error) = HistoryStore::open(&sealed.join("history.db")) else {
        panic!("no database can be created in a sealed folder");
    };
    std::fs::set_permissions(&sealed, std::fs::Permissions::from_mode(0o700))
        .expect("open the folder again for cleanup");
    assert_eq!(error.category_id(), "internal_app_error");
    assert!(
        error.message().contains("Permission denied"),
        "the open must report the denied permission change: {}",
        error.message()
    );
}
