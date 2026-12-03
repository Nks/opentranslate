mod support;

use opentranslate_core::types::history::HistoryListRequest;
use support::{HOUR_MS, add_text, harness, ids_of, list_ids};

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

fn list_with(h: &support::Harness, limit: Option<u32>, offset: Option<u32>) -> Vec<String> {
    let rows = h
        .service
        .history_list(&HistoryListRequest { limit, offset })
        .expect("list answers");
    ids_of(&rows)
}

#[test]
fn an_absent_limit_defaults_to_fifty_rows() {
    let h = harness(true, "forever");
    for step in 0..51 {
        add_text(&format!("row {step}"), step * 1000, &h);
    }
    assert_eq!(list_ids(&h).len(), 50);
    assert_eq!(list_with(&h, Some(100), None).len(), 51);
}

#[test]
fn limit_pages_the_newest_rows() {
    let h = seeded_three();
    assert_eq!(list_with(&h, Some(2), None), vec![THIRD, SECOND]);
    assert_eq!(list_with(&h, Some(1), None), vec![THIRD]);
    assert_eq!(list_with(&h, Some(10), None), vec![THIRD, SECOND, FIRST]);
}

#[test]
fn offset_starts_from_the_requested_position() {
    let h = seeded_three();
    assert_eq!(list_with(&h, None, Some(1)), vec![SECOND, FIRST]);
    assert_eq!(list_with(&h, Some(2), Some(2)), vec![FIRST]);
    assert_eq!(list_with(&h, None, Some(3)), Vec::<String>::new());
    assert_eq!(list_with(&h, Some(2), Some(1)), vec![SECOND, FIRST]);
}

#[test]
fn a_zero_limit_returns_no_rows() {
    let h = seeded_three();
    assert_eq!(list_with(&h, Some(0), None), Vec::<String>::new());
    assert_eq!(list_with(&h, Some(0), Some(2)), Vec::<String>::new());
}

#[test]
fn a_zero_offset_starts_at_the_newest_row() {
    let h = seeded_three();
    assert_eq!(list_with(&h, Some(3), Some(0)), vec![THIRD, SECOND, FIRST]);
}
