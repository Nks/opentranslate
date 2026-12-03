mod support;

use opentranslate_core::types::history::{HistoryEntry, HistoryListRequest};
use support::{HOUR_MS, START_ISO, add_text, base_add, days_ago, harness, ids_of, list_ids};

const FIRST: &str = "00000001-0000-4000-8000-000000000000";
const SECOND: &str = "00000002-0000-4000-8000-000000000000";
const THIRD: &str = "00000003-0000-4000-8000-000000000000";

fn seeded_three() -> support::Harness {
    let h = harness(true, "forever");
    for step in 0..3 {
        add_text(&format!("row {step}"), step * HOUR_MS, &h);
    }
    h
}

#[test]
fn add_returns_the_typed_entry_and_list_reads_the_same_row_back() {
    let h = harness(true, "forever");
    let entry = h
        .service
        .history_add(&base_add())
        .expect("add answers")
        .expect("enabled add stores");
    assert_eq!(
        entry,
        HistoryEntry {
            id: FIRST.to_owned(),
            source_text: "Hello".to_owned(),
            translated_text: "Hola".to_owned(),
            source_language_code: "en".to_owned(),
            target_language_code: "es".to_owned(),
            provider: "libretranslate".to_owned(),
            created_at: START_ISO.to_owned(),
        }
    );
    let rows = h
        .service
        .history_list(&HistoryListRequest::default())
        .expect("list answers");
    assert_eq!(rows, vec![entry]);
}

#[test]
fn list_orders_newest_first() {
    let h = seeded_three();
    assert_eq!(list_ids(&h), vec![THIRD, SECOND, FIRST]);
}

#[test]
fn retention_thirty_days_prunes_by_lexicographic_cutoff() {
    let h = harness(true, "last-30-days");
    add_text("ancient", days_ago(31), &h);
    add_text("boundary", days_ago(30), &h);
    add_text("fresh", 0, &h);
    assert_eq!(list_ids(&h), vec![THIRD, SECOND]);
}

#[test]
fn retention_one_hundred_keeps_the_newest_hundred() {
    let h = harness(true, "last-100-entries");
    for step in 0..101 {
        add_text(&format!("row {step}"), step * 1000, &h);
    }
    let rows = h
        .service
        .history_list(&HistoryListRequest {
            limit: Some(200),
            offset: None,
        })
        .expect("list answers");
    let rows = ids_of(&rows);
    assert_eq!(rows.len(), 100);
    assert!(!rows.contains(&FIRST.to_owned()));
    assert_eq!(rows[0], "00000101-0000-4000-8000-000000000000");
}

#[test]
fn retention_forever_keeps_ancient_rows() {
    let h = harness(true, "forever");
    add_text("ancient", days_ago(400), &h);
    add_text("fresh", 0, &h);
    assert_eq!(list_ids(&h).len(), 2);
}

#[test]
fn rows_sharing_a_created_at_list_newest_insertion_first() {
    let h = harness(true, "forever");
    add_text("earlier", 0, &h);
    add_text("later", 0, &h);
    assert_eq!(list_ids(&h), vec![SECOND, FIRST]);
}

#[test]
fn pruning_one_hundred_drops_the_oldest_insertion_among_equal_stamps() {
    let h = harness(true, "last-100-entries");
    for step in 0..101 {
        add_text(&format!("row {step}"), 0, &h);
    }
    let rows = h
        .service
        .history_list(&HistoryListRequest {
            limit: Some(200),
            offset: None,
        })
        .expect("list answers");
    let rows = ids_of(&rows);
    assert_eq!(rows.len(), 100);
    assert!(!rows.contains(&FIRST.to_owned()));
    assert_eq!(rows[0], "00000101-0000-4000-8000-000000000000");
    assert!(rows.contains(&"00000002-0000-4000-8000-000000000000".to_owned()));
}
