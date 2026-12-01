mod support;

use serde_json::{Value, json};
use support::{Harness, add_text, harness, list_ids, request};

const TYPE_ERROR: &str = "SQLite3 can only bind numbers, strings, bigints, buffers, and null";
const SEEDED: &str = "00000001-0000-4000-8000-000000000000";

fn seeded() -> Harness {
    let h = harness(true, "forever");
    add_text("Del one", 0, &h);
    h
}

fn expect_silent_no_op(req: &Value) {
    let h = seeded();
    assert_eq!(
        h.service.history_delete(&request(req.clone())),
        Ok(()),
        "case {req}"
    );
    assert_eq!(list_ids(&h), vec![SEEDED], "case {req} keeps the row");
}

fn expect_bind_type_error_keeps_the_row(req: &Value) {
    let h = seeded();
    let error = h
        .service
        .history_delete(&request(req.clone()))
        .expect_err("the binder rejects the value");
    assert_eq!(error.category_id(), "unknown");
    assert_eq!(error.error_name(), "TypeError");
    assert_eq!(error.parts().message, TYPE_ERROR);
    assert_eq!(
        error.rendered(),
        format!("[unknown] TypeError: {TYPE_ERROR}")
    );
    assert_eq!(list_ids(&h), vec![SEEDED], "case {req} keeps the row");
}

#[test]
fn delete_id_absent_binds_null_and_keeps_the_row() {
    expect_silent_no_op(&json!({}));
}

#[test]
fn delete_id_null_binds_null_and_keeps_the_row() {
    expect_silent_no_op(&json!({"id": null}));
}

#[test]
fn delete_id_number_binds_real_and_misses_the_text_ids() {
    expect_silent_no_op(&json!({"id": 42}));
}

#[test]
fn delete_id_string_removes_the_matching_row() {
    let h = seeded();
    assert_eq!(
        h.service.history_delete(&request(json!({"id": SEEDED}))),
        Ok(())
    );
    assert_eq!(list_ids(&h), Vec::<String>::new());
}

#[test]
fn delete_id_boolean_throws_bind_type_error_and_keeps_the_row() {
    expect_bind_type_error_keeps_the_row(&json!({"id": true}));
}

#[test]
fn delete_id_array_throws_bind_type_error_and_keeps_the_row() {
    expect_bind_type_error_keeps_the_row(&json!({"id": [1]}));
}

#[test]
fn delete_id_object_throws_bind_type_error_and_keeps_the_row() {
    expect_bind_type_error_keeps_the_row(&json!({"id": {"a": 1}}));
}

#[test]
fn clear_removes_every_row_and_leaves_settings_untouched() {
    let h = harness(true, "forever");
    add_text("one", 0, &h);
    add_text("two", 1000, &h);
    assert_eq!(h.service.history_clear(), Ok(()));
    assert_eq!(list_ids(&h), Vec::<String>::new());
    assert!(h.settings.patches.lock().unwrap().is_empty());
}
