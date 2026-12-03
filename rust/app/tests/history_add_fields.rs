mod support;

use std::sync::Arc;

use support::{
    ConstIds, START_ISO, add_text, base_add, harness, harness_with_ids, list_ids, name_of, open_raw,
};

const SEED_ID: &str = "5f7f0d2a-0000-4000-8000-00000000000a";

fn cell_of(dir: &std::path::Path, column: &str) -> (String, String) {
    let conn = open_raw(&dir.join("history.db"));
    conn.query_row(
        &format!("SELECT typeof({column}), {column} FROM history ORDER BY created_at DESC LIMIT 1"),
        [],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
    .expect("one seeded row")
}

#[test]
fn add_binds_every_field_verbatim_as_text() {
    let h = harness(true, "forever");
    add_text("Hello there", 0, &h);
    let dir = h.dir.path();
    assert_eq!(
        cell_of(dir, "source_text"),
        ("text".to_owned(), "Hello there".to_owned())
    );
    assert_eq!(
        cell_of(dir, "translated_text"),
        ("text".to_owned(), "Hello there translated".to_owned())
    );
    assert_eq!(
        cell_of(dir, "source_lang"),
        ("text".to_owned(), "en".to_owned())
    );
    assert_eq!(
        cell_of(dir, "target_lang"),
        ("text".to_owned(), "es".to_owned())
    );
    assert_eq!(
        cell_of(dir, "provider"),
        ("text".to_owned(), "libretranslate".to_owned())
    );
    assert_eq!(
        cell_of(dir, "created_at"),
        ("text".to_owned(), START_ISO.to_owned())
    );
}

#[test]
fn a_reused_id_fails_saving_with_the_sqlite_cause() {
    let ids = Arc::new(ConstIds(SEED_ID));
    let h = harness_with_ids(true, "forever", ids);
    h.service.history_add(&base_add()).expect("first add");
    let error = h
        .service
        .history_add(&base_add())
        .expect_err("the primary key rejects the twin");
    assert_eq!(name_of(&error), ("unknown", "Error"));
    assert_eq!(
        error.parts().message,
        "History could not be saved: UNIQUE constraint failed: history.id"
    );
    assert_eq!(error.parts().app_text, "History could not be saved: ");
    assert_eq!(
        error.parts().detail.as_deref(),
        Some("UNIQUE constraint failed: history.id")
    );
    assert_eq!(list_ids(&h).len(), 1);
}

#[test]
fn a_failed_save_never_carries_the_stored_text() {
    let ids = Arc::new(ConstIds(SEED_ID));
    let h = harness_with_ids(true, "forever", ids);
    h.service.history_add(&base_add()).expect("first add");
    let error = h
        .service
        .history_add(&base_add())
        .expect_err("the twin is refused");
    let haystack = format!(
        "{}{}{}",
        error.parts().message,
        error.parts().app_text,
        error.parts().detail.as_deref().unwrap_or_default()
    );
    assert!(!haystack.contains("Hello"));
    assert!(!haystack.contains("Hola"));
}
