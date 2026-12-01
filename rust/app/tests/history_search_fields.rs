mod support;

use serde_json::{Value, json};
use support::{Harness, base_add, harness, ids_of, request};

const TYPE_ERROR: &str = "SQLite3 can only bind numbers, strings, bigints, buffers, and null";
const FIRST: &str = "00000001-0000-4000-8000-000000000000";
const SECOND: &str = "00000002-0000-4000-8000-000000000000";

fn searched() -> Harness {
    let h = harness(true, "forever");
    for (source, translated) in [("Text 1", "Uno uno"), ("Text 2", "Dos dos")] {
        let mut input = base_add();
        input["sourceText"] = json!(source);
        input["translatedText"] = json!(translated);
        h.service.history_add(&request(input)).expect("seed row");
    }
    h
}

fn expect_rows(req: &Value, expected: &[&str]) {
    let h = searched();
    let rows = h
        .service
        .history_search(&request(req.clone()))
        .expect("search answers");
    assert_eq!(ids_of(&rows), expected, "case {req}");
}

fn expect_mismatch(req: &Value) {
    let h = searched();
    let error = h
        .service
        .history_search(&request(req.clone()))
        .expect_err("text limit fails at step");
    assert_eq!(error.category_id(), "unknown");
    assert_eq!(error.error_name(), "SqliteError");
    assert_eq!(error.parts().message, "datatype mismatch");
    assert_eq!(error.parts().app_text, "");
    assert_eq!(error.parts().detail.as_deref(), Some("datatype mismatch"));
    assert_eq!(error.rendered(), "[unknown] SqliteError: datatype mismatch");
}

fn expect_bind_type_error(req: &Value) {
    let h = searched();
    let error = h
        .service
        .history_search(&request(req.clone()))
        .expect_err("the binder rejects the value");
    assert_eq!(error.category_id(), "unknown");
    assert_eq!(error.error_name(), "TypeError");
    assert_eq!(error.parts().message, TYPE_ERROR);
    assert_eq!(
        error.rendered(),
        format!("[unknown] TypeError: {TYPE_ERROR}")
    );
}

#[test]
fn search_query_absent_becomes_the_undefined_pattern() {
    expect_rows(&json!({}), &[]);
}

#[test]
fn search_query_null_becomes_the_null_pattern() {
    expect_rows(&json!({"query": null}), &[]);
}

#[test]
fn search_query_string_matches_like_text() {
    expect_rows(&json!({"query": "s"}), &[SECOND]);
}

#[test]
fn search_query_number_becomes_text_without_a_match() {
    expect_rows(&json!({"query": 42}), &[]);
}

#[test]
fn search_query_boolean_becomes_text_without_a_match() {
    expect_rows(&json!({"query": true}), &[]);
}

#[test]
fn search_query_array_joins_into_the_pattern() {
    expect_rows(&json!({"query": [1]}), &[FIRST]);
}

#[test]
fn search_query_object_stringifies_to_the_marker() {
    expect_rows(&json!({"query": {"a": 1}}), &[]);
}

#[test]
fn search_limit_absent_returns_every_match() {
    expect_rows(&json!({"query": "Text"}), &[FIRST, SECOND]);
}

#[test]
fn search_limit_null_falls_back_to_the_default() {
    expect_rows(&json!({"query": "Text", "limit": null}), &[FIRST, SECOND]);
}

#[test]
fn search_limit_string_binds_text_and_mismatches() {
    expect_mismatch(&json!({"query": "Text", "limit": "s"}));
}

#[test]
fn search_limit_number_returns_every_match() {
    expect_rows(&json!({"query": "Text", "limit": 42}), &[FIRST, SECOND]);
}

#[test]
fn search_limit_boolean_throws_bind_type_error() {
    expect_bind_type_error(&json!({"query": "Text", "limit": true}));
}

#[test]
fn search_limit_array_throws_bind_type_error() {
    expect_bind_type_error(&json!({"query": "Text", "limit": [1]}));
}

#[test]
fn search_limit_object_throws_bind_type_error() {
    expect_bind_type_error(&json!({"query": "Text", "limit": {"a": 1}}));
}
