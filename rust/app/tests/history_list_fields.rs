mod support;

use serde_json::{Value, json};
use support::{Harness, base_add, harness, ids_of, request};

const TYPE_ERROR: &str = "SQLite3 can only bind numbers, strings, bigints, buffers, and null";
const FIRST: &str = "00000001-0000-4000-8000-000000000000";
const SECOND: &str = "00000002-0000-4000-8000-000000000000";

fn seeded() -> Harness {
    let h = harness(true, "forever");
    for (source, translated) in [("Alpha", "AlphaT"), ("Beta", "BetaT")] {
        let mut input = base_add();
        input["sourceText"] = json!(source);
        input["translatedText"] = json!(translated);
        h.service.history_add(&request(input)).expect("seed row");
    }
    h
}

fn expect_ids(req: &Value, expected: &[&str]) {
    let h = seeded();
    let rows = h
        .service
        .history_list(&request(req.clone()))
        .expect("list answers");
    assert_eq!(ids_of(&rows), expected, "case {req}");
}

fn expect_mismatch(req: &Value) {
    let h = seeded();
    let error = h
        .service
        .history_list(&request(req.clone()))
        .expect_err("text page bound fails at step");
    assert_eq!(error.category_id(), "unknown");
    assert_eq!(error.error_name(), "SqliteError");
    assert_eq!(error.parts().message, "datatype mismatch");
    assert_eq!(error.parts().app_text, "");
    assert_eq!(error.parts().detail.as_deref(), Some("datatype mismatch"));
    assert_eq!(error.rendered(), "[unknown] SqliteError: datatype mismatch");
}

fn expect_bind_type_error(req: &Value) {
    let h = seeded();
    let error = h
        .service
        .history_list(&request(req.clone()))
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
fn list_limit_absent_defaults_to_the_whole_page() {
    expect_ids(&json!({}), &[FIRST, SECOND]);
}

#[test]
fn list_limit_null_falls_back_to_the_default() {
    expect_ids(&json!({"limit": null}), &[FIRST, SECOND]);
}

#[test]
fn list_limit_string_binds_text_and_mismatches() {
    expect_mismatch(&json!({"limit": "s"}));
}

#[test]
fn list_limit_number_pages_the_query() {
    expect_ids(&json!({"limit": 42}), &[FIRST, SECOND]);
}

#[test]
fn list_limit_boolean_throws_bind_type_error() {
    expect_bind_type_error(&json!({"limit": true}));
}

#[test]
fn list_limit_array_throws_bind_type_error() {
    expect_bind_type_error(&json!({"limit": [1]}));
}

#[test]
fn list_limit_object_throws_bind_type_error() {
    expect_bind_type_error(&json!({"limit": {"a": 1}}));
}

#[test]
fn list_offset_absent_starts_at_the_newest_row() {
    expect_ids(&json!({}), &[FIRST, SECOND]);
}

#[test]
fn list_offset_null_falls_back_to_the_default() {
    expect_ids(&json!({"offset": null}), &[FIRST, SECOND]);
}

#[test]
fn list_offset_string_binds_text_and_mismatches() {
    expect_mismatch(&json!({"offset": "s"}));
}

#[test]
fn list_offset_number_skips_every_seeded_row() {
    expect_ids(&json!({"offset": 42}), &[]);
}

#[test]
fn list_offset_boolean_throws_bind_type_error() {
    expect_bind_type_error(&json!({"offset": true}));
}

#[test]
fn list_offset_array_throws_bind_type_error() {
    expect_bind_type_error(&json!({"offset": [1]}));
}

#[test]
fn list_offset_object_throws_bind_type_error() {
    expect_bind_type_error(&json!({"offset": {"a": 1}}));
}
