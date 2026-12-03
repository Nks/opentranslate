mod support;

use opentranslate_core::types::history::{HistoryDeleteRequest, HistoryListRequest};
use support::{add_text, base_add, harness, list_ids};

fn delete(h: &support::Harness, id: &str) -> Result<(), opentranslate_core::CoreError> {
    h.service
        .history_delete(&HistoryDeleteRequest { id: id.to_owned() })
}

#[test]
fn delete_removes_the_matching_row() {
    let h = harness(true, "forever");
    let first = add_text("one", 0, &h);
    add_text("two", 1000, &h);
    delete(&h, &first.id).expect("delete answers");
    assert_eq!(list_ids(&h).len(), 1);
    let kept = h
        .service
        .history_list(&HistoryListRequest::default())
        .expect("list answers")
        .remove(0);
    assert_eq!(kept.source_text, "two");
}

#[test]
fn delete_of_an_unknown_id_is_accepted_and_keeps_every_row() {
    let h = harness(true, "forever");
    add_text("one", 0, &h);
    for id in ["00000000-0000-4000-8000-000000000000", "", "nope"] {
        delete(&h, id).expect("unknown ids are silent no-ops");
        assert_eq!(list_ids(&h), vec!["00000001-0000-4000-8000-000000000000"]);
    }
}

#[test]
fn deleting_twice_is_the_second_time_a_silent_no_op() {
    let h = harness(true, "forever");
    let only = add_text("one", 0, &h);
    delete(&h, &only.id).expect("first delete");
    delete(&h, &only.id).expect("second delete");
    assert_eq!(list_ids(&h), Vec::<String>::new());
}

#[test]
fn clear_removes_every_row_and_leaves_settings_untouched() {
    let h = harness(true, "forever");
    add_text("one", 0, &h);
    add_text("two", 1000, &h);
    h.service.history_clear().expect("clear answers");
    assert_eq!(list_ids(&h), Vec::<String>::new());
    assert!(h.settings.patches.lock().unwrap().is_empty());
    h.service.history_add(&base_add()).expect("add answers");
    assert_eq!(list_ids(&h).len(), 1);
}

#[test]
fn clear_on_an_already_empty_store_answers_and_touches_nothing() {
    let h = harness(true, "forever");
    h.service.history_clear().expect("clear answers");
    assert_eq!(list_ids(&h), Vec::<String>::new());
    assert!(h.settings.patches.lock().unwrap().is_empty());
}
