mod support;

use std::sync::Arc;

use serde_json::{Value, json};
use support::{
    ConstIds, START_ISO, START_MS, add_text, base_add, harness, harness_with_ids, ids_of, list_ids,
    name_of, request,
};

const HOUR_MS: i64 = 3_600_000;

#[test]
fn add_returns_the_entry_and_list_reads_it_back() {
    let h = harness(true, "forever");
    let entry = h
        .service
        .history_add(&request(base_add()))
        .unwrap()
        .unwrap();
    assert_eq!(entry.id, "00000001-0000-4000-8000-000000000000");
    assert_eq!(entry.created_at, START_ISO);
    assert_eq!(entry.source_text, json!("Hello"));
    assert_eq!(entry.provider, json!("libretranslate"));
    let rows = h.service.history_list(&request(json!({}))).unwrap();
    assert_eq!(
        serde_json::to_value(&rows[0]).unwrap(),
        serde_json::to_value(&entry).unwrap()
    );
}

#[test]
fn add_absent_or_null_field_binds_null_and_hits_not_null_constraint() {
    let h = harness(true, "forever");
    let columns: [(&str, &str); 5] = [
        ("sourceText", "history.source_text"),
        ("translatedText", "history.translated_text"),
        ("sourceLanguageCode", "history.source_lang"),
        ("targetLanguageCode", "history.target_lang"),
        ("provider", "history.provider"),
    ];
    for (field, column) in columns {
        let expected = format!("[unknown] SqliteError: NOT NULL constraint failed: {column}");
        let mut absent = base_add();
        absent.as_object_mut().unwrap().remove(field);
        let missing = h.service.history_add(&request(absent)).unwrap_err();
        assert_eq!(missing.rendered(), expected, "absent {field}");
        assert_eq!(
            name_of(&missing),
            ("unknown", "SqliteError"),
            "absent {field}"
        );
        let mut nulled = base_add();
        nulled
            .as_object_mut()
            .unwrap()
            .insert(field.to_owned(), Value::Null);
        let explicit_null = h.service.history_add(&request(nulled)).unwrap_err();
        assert_eq!(explicit_null.rendered(), expected, "null {field}");
        assert_eq!(
            name_of(&explicit_null),
            ("unknown", "SqliteError"),
            "null {field}"
        );
    }
    assert_eq!(list_ids(&h), Vec::<String>::new());
}

#[test]
fn add_boolean_or_object_field_throws_the_driver_type_error() {
    let h = harness(true, "forever");
    for bad in [json!(true), json!({"a": 1}), json!([1])] {
        let mut input = base_add();
        input["sourceText"] = bad;
        let error = h.service.history_add(&request(input)).unwrap_err();
        assert_eq!(name_of(&error), ("unknown", "TypeError"));
        assert_eq!(error.parts().app_text, "");
    }
    assert_eq!(list_ids(&h), Vec::<String>::new());
}

#[test]
fn add_twice_with_the_same_id_fails_the_unique_constraint() {
    let ids = Arc::new(ConstIds("5f7f0d2a-0000-4000-8000-00000000000a"));
    let h = harness_with_ids(true, "forever", ids);
    h.service.history_add(&request(base_add())).unwrap();
    let error = h.service.history_add(&request(base_add())).unwrap_err();
    assert_eq!(name_of(&error), ("unknown", "SqliteError"));
    assert_eq!(list_ids(&h).len(), 1);
}

#[test]
fn list_orders_desc_and_pages_with_loose_values() {
    let h = harness(true, "forever");
    for step in 0..3 {
        let mut input = base_add();
        input["sourceText"] = json!(format!("row {step}"));
        h.clock.set(START_MS + step * HOUR_MS);
        h.service.history_add(&request(input)).unwrap();
    }
    let (newest, middle, oldest) = (
        "00000003-0000-4000-8000-000000000000",
        "00000002-0000-4000-8000-000000000000",
        "00000001-0000-4000-8000-000000000000",
    );
    let cases: Vec<(Value, Vec<&str>)> = vec![
        (json!({}), vec![newest, middle, oldest]),
        (json!({"limit": 2}), vec![newest, middle]),
        (json!({"limit": 2, "offset": 2}), vec![oldest]),
        (json!({"limit": 0}), vec![]),
        (json!({"limit": -1}), vec![newest, middle, oldest]),
        (json!({"limit": "2"}), vec![newest, middle]),
        (json!({"limit": null}), vec![newest, middle, oldest]),
        (json!({"offset": "1"}), vec![middle, oldest]),
        (json!({"offset": -1}), vec![newest, middle, oldest]),
    ];
    for (req, expected) in cases {
        let rows = h.service.history_list(&request(req.clone())).unwrap();
        assert_eq!(ids_of(&rows), expected, "case {req}");
    }
    let mismatch = h
        .service
        .history_list(&request(json!({"limit": 2.5})))
        .unwrap_err();
    assert_eq!(name_of(&mismatch), ("unknown", "SqliteError"));
    let bad_type = h
        .service
        .history_list(&request(json!({"limit": true})))
        .unwrap_err();
    assert_eq!(name_of(&bad_type), ("unknown", "TypeError"));
}

#[test]
fn default_limit_returns_fifty_rows() {
    let h = harness(true, "forever");
    for step in 0..51 {
        add_text(&format!("row {step}"), step * 1000, &h);
    }
    assert_eq!(
        h.service.history_list(&request(json!({}))).unwrap().len(),
        50
    );
    assert_eq!(
        h.service
            .history_list(&request(json!({"limit": -1})))
            .unwrap()
            .len(),
        51
    );
}

#[test]
fn search_matches_like_the_driver_with_live_wildcards() {
    let h = harness(true, "forever");
    add_text("Hello world", 0, &h);
    add_text("50% off", HOUR_MS, &h);
    let cases: Vec<(Value, Vec<&str>)> = vec![
        (json!({"query": "hello"}), vec!["Hello world"]),
        (json!({"query": "%"}), vec!["50% off", "Hello world"]),
        (json!({"query": "_off"}), vec!["50% off"]),
        (json!({"query": "orl_"}), vec!["Hello world"]),
        (json!({"query": ""}), vec!["50% off", "Hello world"]),
        (json!({"query": 42}), vec![]),
        (json!({"query": null}), vec![]),
        (json!({"limit": 2}), vec![]),
        (json!({"query": "%", "limit": 1}), vec!["50% off"]),
    ];
    for (req, expected) in cases {
        let rows = h.service.history_search(&request(req.clone())).unwrap();
        let texts: Vec<String> = rows
            .iter()
            .map(|row| row.source_text.as_str().unwrap_or_default().to_owned())
            .collect();
        assert_eq!(texts, expected, "case {req}");
    }
}

#[test]
fn delete_removes_the_row_and_loose_ids_are_no_ops() {
    let h = harness(true, "forever");
    add_text("one", 0, &h);
    let added = h
        .service
        .history_list(&request(json!({})))
        .unwrap()
        .remove(0);
    assert_eq!(
        h.service.history_delete(&request(json!({"id": added.id}))),
        Ok(())
    );
    assert_eq!(serde_json::to_value(()).unwrap(), Value::Null);
    assert_eq!(list_ids(&h), Vec::<String>::new());
    for loose in [
        json!({"id": added.id}),
        json!({"id": "nope"}),
        json!({"id": null}),
        json!({"id": 42}),
        json!({}),
    ] {
        assert_eq!(
            h.service.history_delete(&request(loose.clone())),
            Ok(()),
            "case {loose}"
        );
    }
    let bad_type = h
        .service
        .history_delete(&request(json!({"id": true})))
        .unwrap_err();
    assert_eq!(name_of(&bad_type), ("unknown", "TypeError"));
}

#[test]
fn clear_empties_rows_and_leaves_settings_untouched() {
    let h = harness(true, "forever");
    add_text("one", 0, &h);
    add_text("two", HOUR_MS, &h);
    h.service.history_clear().unwrap();
    assert_eq!(list_ids(&h), Vec::<String>::new());
    assert!(h.settings.patches.lock().unwrap().is_empty());
    assert!(
        h.service
            .history_list(&request(json!({})))
            .unwrap()
            .is_empty()
    );
}
