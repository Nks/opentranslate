mod support;

use std::fs;
use std::sync::Arc;

use opentranslate_core::HistoryService;
use opentranslate_core::types::history::{
    HistoryDeleteRequest, HistoryEntry, HistoryListRequest, HistorySearchRequest,
};
use support::{
    FakeSettings, FixedClock, START_ISO, START_MS, SeqIds, add_text, base_add, harness, name_of,
    open_raw,
};

fn service_over(dir: &std::path::Path) -> HistoryService {
    HistoryService::new(
        dir,
        Arc::new(FakeSettings::new(true, "forever")),
        Arc::new(FixedClock::new(START_MS)),
        Arc::new(SeqIds::default()),
    )
}

fn rows_of(service: &HistoryService) -> Vec<HistoryEntry> {
    service
        .history_list(&HistoryListRequest::default())
        .expect("list answers")
}

#[test]
fn an_old_better_sqlite3_database_opens_reads_and_appends() {
    let dir = tempfile::tempdir().expect("tempdir for the fixture database");
    fs::write(
        dir.path().join("history.db"),
        include_bytes!("fixtures/history-better-sqlite3.db"),
    )
    .expect("fixture written");
    let service = service_over(dir.path());
    assert_eq!(
        rows_of(&service),
        vec![
            HistoryEntry {
                id: "22222222-2222-4222-8222-222222222222".to_owned(),
                source_text: "42.0".to_owned(),
                translated_text: "50% off".to_owned(),
                source_language_code: "fr".to_owned(),
                target_language_code: "de".to_owned(),
                provider: "libretranslate".to_owned(),
                created_at: "2023-11-14T11:00:00.000Z".to_owned(),
            },
            HistoryEntry {
                id: "11111111-1111-4111-8111-111111111111".to_owned(),
                source_text: "Hello world".to_owned(),
                translated_text: "Hola mundo".to_owned(),
                source_language_code: "en".to_owned(),
                target_language_code: "es".to_owned(),
                provider: "google".to_owned(),
                created_at: "2023-11-14T10:00:00.000Z".to_owned(),
            },
        ]
    );
    service
        .history_add(&base_add())
        .expect("append to old file");
    let after = rows_of(&service);
    assert_eq!(after.len(), 3);
    assert_eq!(after[0].created_at, START_ISO);
}

#[test]
fn odd_stored_types_in_text_columns_read_back_as_plain_text() {
    let dir = tempfile::tempdir().expect("tempdir for the odd-row database");
    let conn = open_raw(&dir.path().join("history.db"));
    conn.execute_batch(
        "CREATE TABLE history (
           id              TEXT PRIMARY KEY,
           source_text     TEXT NOT NULL,
           translated_text TEXT NOT NULL,
           source_lang     TEXT NOT NULL,
           target_lang     TEXT NOT NULL,
           provider        TEXT NOT NULL,
           created_at      TEXT NOT NULL
         );",
    )
    .expect("old schema created");
    conn.execute(
        "INSERT INTO history VALUES ('odd-1', x'626c6f626279', 7, 'en', 8.5, 'libretranslate', '2023-11-14T10:00:00.000Z')",
        [],
    )
    .expect("odd row written");
    conn.execute(
        "INSERT INTO history VALUES ('odd-2', 'plain', 'translated', 'en', 'es', 'google', '2023-11-14T11:00:00.000Z')",
        [],
    )
    .expect("plain row written");
    drop(conn);
    let service = service_over(dir.path());
    assert_eq!(
        rows_of(&service),
        vec![
            HistoryEntry {
                id: "odd-2".to_owned(),
                source_text: "plain".to_owned(),
                translated_text: "translated".to_owned(),
                source_language_code: "en".to_owned(),
                target_language_code: "es".to_owned(),
                provider: "google".to_owned(),
                created_at: "2023-11-14T11:00:00.000Z".to_owned(),
            },
            HistoryEntry {
                id: "odd-1".to_owned(),
                source_text: "blobby".to_owned(),
                translated_text: "7".to_owned(),
                source_language_code: "en".to_owned(),
                target_language_code: "8.5".to_owned(),
                provider: "libretranslate".to_owned(),
                created_at: "2023-11-14T10:00:00.000Z".to_owned(),
            },
        ]
    );
    service
        .history_add(&base_add())
        .expect("append beside odd rows");
    assert_eq!(rows_of(&service).len(), 3);
}

#[test]
fn wal_mode_is_set_and_sidecar_exists_while_open() {
    let h = harness(true, "forever");
    add_text("one", 0, &h);
    let mode: String = open_raw(&h.dir.path().join("history.db"))
        .query_row("PRAGMA journal_mode", [], |row| row.get(0))
        .expect("pragma answers");
    assert_eq!(mode, "wal");
    let names: Vec<String> = fs::read_dir(h.dir.path())
        .expect("dir readable")
        .map(|entry| {
            entry
                .expect("dir entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert!(
        names.contains(&"history.db-wal".to_owned()),
        "names {names:?}"
    );
}

#[test]
fn a_lost_table_fails_reading_with_the_read_text_and_no_leaks() {
    let h = harness(true, "forever");
    add_text("Hello stored", 0, &h);
    open_raw(&h.dir.path().join("history.db"))
        .execute("DROP TABLE history", [])
        .expect("table dropped from outside");
    let list_error = h
        .service
        .history_list(&HistoryListRequest::default())
        .expect_err("reading a lost table fails");
    assert_eq!(name_of(&list_error), ("unknown", "Error"));
    assert_eq!(list_error.parts().app_text, "History could not be read: ");
    assert!(
        list_error
            .parts()
            .message
            .starts_with("History could not be read: ")
    );
    assert!(list_error.parts().message.contains("no such table"));
    let search_error = h
        .service
        .history_search(&HistorySearchRequest {
            query: "hidden needle".to_owned(),
            limit: None,
        })
        .expect_err("searching a lost table fails");
    let haystack = format!(
        "{}{}{}",
        search_error.parts().message,
        search_error.parts().app_text,
        search_error.parts().detail.as_deref().unwrap_or_default()
    );
    assert!(!haystack.contains("needle"));
    assert!(!haystack.contains("stored"));
}

#[test]
fn undecodable_and_null_stored_values_read_as_text_and_stay_deletable() {
    let dir = tempfile::tempdir().expect("tempdir for the damaged-cell database");
    let conn = open_raw(&dir.path().join("history.db"));
    conn.execute_batch(
        "CREATE TABLE history (
           id              TEXT PRIMARY KEY,
           source_text     TEXT,
           translated_text TEXT,
           source_lang     TEXT,
           target_lang     TEXT,
           provider        TEXT,
           created_at      TEXT
         );",
    )
    .expect("old schema created");
    conn.execute(
        "INSERT INTO history VALUES ('broken-1', x'66ff6f6f', NULL, 'en', 'es', 'google', '2023-11-14T10:00:00.000Z')",
        [],
    )
    .expect("undecodable row written");
    conn.execute(
        "INSERT INTO history VALUES ('plain-1', 'plain', 'translated', 'en', 'es', 'libretranslate', '2023-11-14T11:00:00.000Z')",
        [],
    )
    .expect("plain row written");
    drop(conn);
    let service = service_over(dir.path());
    assert_eq!(
        rows_of(&service),
        vec![
            HistoryEntry {
                id: "plain-1".to_owned(),
                source_text: "plain".to_owned(),
                translated_text: "translated".to_owned(),
                source_language_code: "en".to_owned(),
                target_language_code: "es".to_owned(),
                provider: "libretranslate".to_owned(),
                created_at: "2023-11-14T11:00:00.000Z".to_owned(),
            },
            HistoryEntry {
                id: "broken-1".to_owned(),
                source_text: "f\u{FFFD}oo".to_owned(),
                translated_text: String::new(),
                source_language_code: "en".to_owned(),
                target_language_code: "es".to_owned(),
                provider: "google".to_owned(),
                created_at: "2023-11-14T10:00:00.000Z".to_owned(),
            },
        ]
    );
    service
        .history_delete(&HistoryDeleteRequest {
            id: "broken-1".to_owned(),
        })
        .expect("the undecodable row can be deleted");
    assert_eq!(
        rows_of(&service),
        vec![HistoryEntry {
            id: "plain-1".to_owned(),
            source_text: "plain".to_owned(),
            translated_text: "translated".to_owned(),
            source_language_code: "en".to_owned(),
            target_language_code: "es".to_owned(),
            provider: "libretranslate".to_owned(),
            created_at: "2023-11-14T11:00:00.000Z".to_owned(),
        }]
    );
}

#[test]
fn a_read_only_database_file_still_reads_and_refuses_saving() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().expect("tempdir for the read-only database");
    let db = dir.path().join("history.db");
    {
        let service = service_over(dir.path());
        service
            .history_add(&base_add())
            .expect("seed before read-only");
    }
    std::fs::set_permissions(&db, std::fs::Permissions::from_mode(0o444)).expect("chmod read-only");
    let service = service_over(dir.path());
    assert_eq!(
        rows_of(&service).len(),
        1,
        "opening a read-only file works and list reads it"
    );
    let error = service
        .history_add(&base_add())
        .expect_err("add answers with the saved text");
    assert_eq!(name_of(&error), ("unknown", "Error"));
    assert_eq!(error.parts().app_text, "History could not be saved: ");
    let cause = error.parts().detail.as_deref().expect("cause kept");
    assert_eq!(
        error.parts().message,
        format!("History could not be saved: {cause}")
    );
    assert!(!error.parts().message.contains("Hello"));
}
