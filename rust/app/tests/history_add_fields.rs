mod support;

use serde_json::{Value, json};
use support::{base_add, harness, list_ids, request};

const TYPE_ERROR: &str = "SQLite3 can only bind numbers, strings, bigints, buffers, and null";

fn args_with(field: &str, value: Option<Value>) -> Value {
    let mut args = base_add();
    let object = args.as_object_mut().expect("base add is an object");
    match value {
        None => {
            object.remove(field);
        }
        Some(inner) => {
            object.insert(field.to_owned(), inner);
        }
    }
    args
}

fn expect_constraint(field: &str, column: &str, value: Option<Value>) {
    let h = harness(true, "forever");
    let error = h
        .service
        .history_add(&request(args_with(field, value)))
        .expect_err("not null rejects the row");
    let message = format!("NOT NULL constraint failed: {column}");
    assert_eq!(error.category_id(), "unknown");
    assert_eq!(error.error_name(), "SqliteError");
    assert_eq!(error.parts().message, message);
    assert_eq!(error.parts().app_text, "");
    assert_eq!(error.parts().detail.as_deref(), Some(message.as_str()));
    assert_eq!(
        error.rendered(),
        format!("[unknown] SqliteError: {message}")
    );
    assert_eq!(list_ids(&h), Vec::<String>::new());
}

fn expect_bind_type_error(field: &str, value: Value) {
    let h = harness(true, "forever");
    let error = h
        .service
        .history_add(&request(args_with(field, Some(value))))
        .expect_err("the binder rejects the value");
    assert_eq!(error.category_id(), "unknown");
    assert_eq!(error.error_name(), "TypeError");
    assert_eq!(error.parts().message, TYPE_ERROR);
    assert_eq!(error.parts().app_text, "");
    assert_eq!(
        error.rendered(),
        format!("[unknown] TypeError: {TYPE_ERROR}")
    );
    assert_eq!(list_ids(&h), Vec::<String>::new());
}

fn expect_stored(field: &str, submitted: Value, echoed: &Value, stored: &Value) {
    let h = harness(true, "forever");
    let entry = h
        .service
        .history_add(&request(args_with(field, Some(submitted))))
        .expect("add accepts")
        .expect("enabled echo returns the entry");
    let echo: Value = serde_json::to_value(&entry).expect("entry serializes");
    assert_eq!(echo[field], *echoed);
    let rows = h
        .service
        .history_list(&request(json!({})))
        .expect("list reads back");
    assert_eq!(rows.len(), 1);
    let stored_row: Value = serde_json::to_value(&rows[0]).expect("row serializes");
    assert_eq!(stored_row[field], *stored);
}

#[test]
fn add_source_text_absent_hits_not_null_constraint() {
    expect_constraint("sourceText", "history.source_text", None);
}

#[test]
fn add_source_text_null_hits_not_null_constraint() {
    expect_constraint("sourceText", "history.source_text", Some(Value::Null));
}

#[test]
fn add_source_text_string_is_stored_as_text() {
    expect_stored("sourceText", json!("s"), &json!("s"), &json!("s"));
}

#[test]
fn add_source_text_number_echoes_and_stores_real_text() {
    expect_stored("sourceText", json!(42), &json!(42), &json!("42.0"));
}

#[test]
fn add_source_text_boolean_throws_bind_type_error() {
    expect_bind_type_error("sourceText", json!(true));
}

#[test]
fn add_source_text_array_throws_bind_type_error() {
    expect_bind_type_error("sourceText", json!([1]));
}

#[test]
fn add_source_text_object_throws_bind_type_error() {
    expect_bind_type_error("sourceText", json!({"a": 1}));
}

#[test]
fn add_translated_text_absent_hits_not_null_constraint() {
    expect_constraint("translatedText", "history.translated_text", None);
}

#[test]
fn add_translated_text_null_hits_not_null_constraint() {
    expect_constraint(
        "translatedText",
        "history.translated_text",
        Some(Value::Null),
    );
}

#[test]
fn add_translated_text_string_is_stored_as_text() {
    expect_stored("translatedText", json!("s"), &json!("s"), &json!("s"));
}

#[test]
fn add_translated_text_number_echoes_and_stores_real_text() {
    expect_stored("translatedText", json!(42), &json!(42), &json!("42.0"));
}

#[test]
fn add_translated_text_boolean_throws_bind_type_error() {
    expect_bind_type_error("translatedText", json!(true));
}

#[test]
fn add_translated_text_array_throws_bind_type_error() {
    expect_bind_type_error("translatedText", json!([1]));
}

#[test]
fn add_translated_text_object_throws_bind_type_error() {
    expect_bind_type_error("translatedText", json!({"a": 1}));
}

#[test]
fn add_source_language_code_absent_hits_not_null_constraint() {
    expect_constraint("sourceLanguageCode", "history.source_lang", None);
}

#[test]
fn add_source_language_code_null_hits_not_null_constraint() {
    expect_constraint(
        "sourceLanguageCode",
        "history.source_lang",
        Some(Value::Null),
    );
}

#[test]
fn add_source_language_code_string_is_stored_as_text() {
    expect_stored("sourceLanguageCode", json!("s"), &json!("s"), &json!("s"));
}

#[test]
fn add_source_language_code_number_echoes_and_stores_real_text() {
    expect_stored("sourceLanguageCode", json!(42), &json!(42), &json!("42.0"));
}

#[test]
fn add_source_language_code_boolean_throws_bind_type_error() {
    expect_bind_type_error("sourceLanguageCode", json!(true));
}

#[test]
fn add_source_language_code_array_throws_bind_type_error() {
    expect_bind_type_error("sourceLanguageCode", json!([1]));
}

#[test]
fn add_source_language_code_object_throws_bind_type_error() {
    expect_bind_type_error("sourceLanguageCode", json!({"a": 1}));
}

#[test]
fn add_target_language_code_absent_hits_not_null_constraint() {
    expect_constraint("targetLanguageCode", "history.target_lang", None);
}

#[test]
fn add_target_language_code_null_hits_not_null_constraint() {
    expect_constraint(
        "targetLanguageCode",
        "history.target_lang",
        Some(Value::Null),
    );
}

#[test]
fn add_target_language_code_string_is_stored_as_text() {
    expect_stored("targetLanguageCode", json!("s"), &json!("s"), &json!("s"));
}

#[test]
fn add_target_language_code_number_echoes_and_stores_real_text() {
    expect_stored("targetLanguageCode", json!(42), &json!(42), &json!("42.0"));
}

#[test]
fn add_target_language_code_boolean_throws_bind_type_error() {
    expect_bind_type_error("targetLanguageCode", json!(true));
}

#[test]
fn add_target_language_code_array_throws_bind_type_error() {
    expect_bind_type_error("targetLanguageCode", json!([1]));
}

#[test]
fn add_target_language_code_object_throws_bind_type_error() {
    expect_bind_type_error("targetLanguageCode", json!({"a": 1}));
}

#[test]
fn add_provider_absent_hits_not_null_constraint() {
    expect_constraint("provider", "history.provider", None);
}

#[test]
fn add_provider_null_hits_not_null_constraint() {
    expect_constraint("provider", "history.provider", Some(Value::Null));
}

#[test]
fn add_provider_string_is_stored_as_text() {
    expect_stored("provider", json!("s"), &json!("s"), &json!("s"));
}

#[test]
fn add_provider_number_echoes_and_stores_real_text() {
    expect_stored("provider", json!(42), &json!(42), &json!("42.0"));
}

#[test]
fn add_provider_boolean_throws_bind_type_error() {
    expect_bind_type_error("provider", json!(true));
}

#[test]
fn add_provider_array_throws_bind_type_error() {
    expect_bind_type_error("provider", json!([1]));
}

#[test]
fn add_provider_object_throws_bind_type_error() {
    expect_bind_type_error("provider", json!({"a": 1}));
}
