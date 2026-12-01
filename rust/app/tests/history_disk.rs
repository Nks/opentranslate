mod support;

use std::fs;
use std::path::Path;
use std::sync::Arc;

use opentranslate_core::HistoryService;
use serde_json::json;
use support::{
    FakeSettings, FixedClock, START_ISO, START_MS, SeqIds, TempDir, add_text, base_add, days_ago,
    harness, ids_of, list_ids, open_raw, request,
};

fn cell_of(dir: &Path, column: &str) -> (String, String) {
    let conn = open_raw(&dir.join("history.db"));
    conn.query_row(
        &format!("SELECT typeof({column}), {column} FROM history ORDER BY created_at DESC LIMIT 1"),
        [],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
    .unwrap()
}

#[test]
fn add_number_field_echoes_the_number_and_stores_the_text_form() {
    let h = harness(true, "forever");
    let mut input = base_add();
    input["sourceText"] = json!(42);
    let entry = h.service.history_add(&request(input)).unwrap().unwrap();
    assert_eq!(entry.source_text, json!(42));
    let rows = h.service.history_list(&request(json!({}))).unwrap();
    assert_eq!(rows[0].source_text, json!("42.0"));
    assert_eq!(
        cell_of(h.dir.path(), "source_text"),
        ("text".to_owned(), "42.0".to_owned())
    );
}

#[test]
fn retention_thirty_days_prunes_by_lexicographic_cutoff() {
    let h = harness(true, "last-30-days");
    add_text("ancient", days_ago(31), &h);
    add_text("boundary", days_ago(30), &h);
    add_text("fresh", 0, &h);
    assert_eq!(
        list_ids(&h),
        vec![
            "00000003-0000-4000-8000-000000000000",
            "00000002-0000-4000-8000-000000000000",
        ]
    );
}

#[test]
fn retention_one_hundred_keeps_the_newest_hundred() {
    let h = harness(true, "last-100-entries");
    for step in 0..101 {
        add_text(&format!("row {step}"), step * 1000, &h);
    }
    let rows = h
        .service
        .history_list(&request(json!({"limit": -1})))
        .unwrap();
    assert_eq!(rows.len(), 100);
    assert!(!ids_of(&rows).contains(&"00000001-0000-4000-8000-000000000000".to_owned()));
    assert_eq!(rows[0].id, "00000101-0000-4000-8000-000000000000");
}

#[test]
fn retention_forever_keeps_ancient_rows() {
    let h = harness(true, "forever");
    add_text("ancient", days_ago(400), &h);
    add_text("fresh", 0, &h);
    assert_eq!(list_ids(&h).len(), 2);
}

#[test]
fn better_sqlite3_fixture_opens_reads_and_appends() {
    let dir = TempDir::new();
    fs::write(
        dir.path().join("history.db"),
        include_bytes!("fixtures/history-better-sqlite3.db"),
    )
    .unwrap();
    let settings = Arc::new(FakeSettings::new(true, "forever"));
    let clock = Arc::new(FixedClock::new(START_MS));
    let service = HistoryService::new(
        dir.path(),
        settings.clone(),
        clock.clone(),
        Arc::new(SeqIds::default()),
    );
    let rows = service.history_list(&request(json!({}))).unwrap();
    assert_eq!(
        serde_json::to_value(&rows).unwrap(),
        json!([
            {
                "id": "22222222-2222-4222-8222-222222222222",
                "sourceText": "42.0",
                "translatedText": "50% off",
                "sourceLanguageCode": "fr",
                "targetLanguageCode": "de",
                "provider": "libretranslate",
                "createdAt": "2023-11-14T11:00:00.000Z"
            },
            {
                "id": "11111111-1111-4111-8111-111111111111",
                "sourceText": "Hello world",
                "translatedText": "Hola mundo",
                "sourceLanguageCode": "en",
                "targetLanguageCode": "es",
                "provider": "google",
                "createdAt": "2023-11-14T10:00:00.000Z"
            }
        ])
    );
    service.history_add(&request(base_add())).unwrap();
    let after = service.history_list(&request(json!({}))).unwrap();
    assert_eq!(after.len(), 3);
    assert_eq!(after[0].created_at, START_ISO);
}

#[test]
fn wal_mode_is_set_and_sidecar_exists_while_open() {
    let h = harness(true, "forever");
    add_text("one", 0, &h);
    let mode: String = open_raw(&h.dir.path().join("history.db"))
        .query_row("PRAGMA journal_mode", [], |row| row.get(0))
        .unwrap();
    assert_eq!(mode, "wal");
    let names: Vec<String> = fs::read_dir(h.dir.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        names.contains(&"history.db-wal".to_owned()),
        "names {names:?}"
    );
}
