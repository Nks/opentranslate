mod support;

use opentranslate_core::types::history::HistorySearchRequest;
use support::{HOUR_MS, add_text, harness, ids_of};

const FIRST: &str = "00000001-0000-4000-8000-000000000000";
const SECOND: &str = "00000002-0000-4000-8000-000000000000";
const THIRD: &str = "00000003-0000-4000-8000-000000000000";
const FOURTH: &str = "00000004-0000-4000-8000-000000000000";

fn seeded() -> support::Harness {
    let h = harness(true, "forever");
    add_text("Hello world", 0, &h);
    add_text("50% off", HOUR_MS, &h);
    add_text("10_x", 2 * HOUR_MS, &h);
    add_text("back\\slash", 3 * HOUR_MS, &h);
    h
}

fn search(h: &support::Harness, query: &str, limit: Option<u32>) -> Vec<String> {
    let rows = h
        .service
        .history_search(&HistorySearchRequest {
            query: query.to_owned(),
            limit,
        })
        .expect("search answers");
    ids_of(&rows)
}

#[test]
fn search_finds_both_the_source_and_the_translated_text() {
    let h = seeded();
    assert_eq!(search(&h, "Hello world", None), vec![FIRST]);
    assert_eq!(search(&h, "world translated", None), vec![FIRST]);
    assert_eq!(
        search(&h, "translated", None),
        vec![FOURTH, THIRD, SECOND, FIRST]
    );
}

#[test]
fn search_is_a_contains_match() {
    let h = seeded();
    assert_eq!(search(&h, "ell", None), vec![FIRST]);
    assert_eq!(search(&h, "o", None), vec![SECOND, FIRST]);
}

#[test]
fn search_treats_percent_and_underscore_as_plain_characters() {
    let h = seeded();
    assert_eq!(search(&h, "%", None), vec![SECOND]);
    assert_eq!(search(&h, "_", None), vec![THIRD]);
    assert_eq!(search(&h, "%off%", None), Vec::<String>::new());
    assert_eq!(search(&h, "0% o", None), vec![SECOND]);
    assert_eq!(search(&h, "0_x", None), vec![THIRD]);
    assert_eq!(search(&h, "50% off", None), vec![SECOND]);
}

#[test]
fn search_treats_the_escape_character_as_a_plain_character() {
    let h = seeded();
    assert_eq!(search(&h, "\\", None), vec![FOURTH]);
    assert_eq!(search(&h, "back\\slash", None), vec![FOURTH]);
}

#[test]
fn an_empty_query_returns_every_row() {
    let h = seeded();
    assert_eq!(search(&h, "", None), vec![FOURTH, THIRD, SECOND, FIRST]);
}

#[test]
fn search_orders_equal_stamps_by_insertion_newest_first() {
    let h = harness(true, "forever");
    add_text("twin one", 0, &h);
    add_text("twin two", 0, &h);
    assert_eq!(search(&h, "twin", None), vec![SECOND, FIRST]);
}

#[test]
fn search_paging_applies_the_limit_newest_first() {
    let h = seeded();
    assert_eq!(search(&h, "translated", Some(2)), vec![FOURTH, THIRD]);
    assert_eq!(search(&h, "translated", Some(0)), Vec::<String>::new());
    let h = harness(true, "forever");
    for step in 0..51 {
        add_text(&format!("row {step}"), step * 1000, &h);
    }
    assert_eq!(search(&h, "translated", None).len(), 50);
}
