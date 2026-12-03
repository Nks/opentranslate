mod core_support;

use core_support::{CoreHarness, add_default, core_harness, listed_ids, toggle};
use serde_json::Value;

fn enabled_in_settings(h: &CoreHarness) -> Value {
    let file: Value =
        serde_json::from_str(&h.dir.settings_text()).expect("settings written as json");
    file["app"]["historyEnabled"].clone()
}

#[test]
fn toggle_false_persists_the_flag_and_gates_add() {
    let h = core_harness();
    toggle(&h.core, false).expect("boolean accepted");
    assert_eq!(enabled_in_settings(&h), serde_json::json!(false));
    assert!(add_default(&h.core).is_none());
    assert_eq!(listed_ids(&h.core), Vec::<String>::new());
}

#[test]
fn toggle_true_reopens_add_after_false() {
    let h = core_harness();
    toggle(&h.core, false).expect("false accepted");
    toggle(&h.core, true).expect("true accepted");
    assert_eq!(enabled_in_settings(&h), serde_json::json!(true));
    assert!(add_default(&h.core).is_some());
    assert_eq!(listed_ids(&h.core).len(), 1);
}

#[test]
fn toggle_never_stores_a_history_row() {
    let h = core_harness();
    add_default(&h.core).expect("seeded row");
    toggle(&h.core, false).expect("toggle answers");
    toggle(&h.core, true).expect("toggle answers");
    assert_eq!(listed_ids(&h.core).len(), 1);
}
