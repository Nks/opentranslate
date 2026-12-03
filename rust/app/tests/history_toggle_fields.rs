mod core_support;

use core_support::{CoreHarness, add_default, core_harness, listed_ids, request};
use opentranslate_core::CoreError;
use opentranslate_core::core::Core;
use opentranslate_core::types::history::HistoryToggleRequest;
use serde_json::{Value, json};

fn toggle(core: &Core, payload: Value) -> Result<(), CoreError> {
    let input: HistoryToggleRequest = request(payload);
    core.history_toggle(&input)
}

fn expect_rejected(h: &CoreHarness, payload: &Value, tail: &str) {
    let error = toggle(&h.core, payload.clone()).expect_err("settings reject the value");
    assert_eq!(error.category_id(), "unknown");
    assert_eq!(error.error_name(), "Error");
    let message = format!("Invalid settings update at app.historyEnabled: {tail}");
    assert_eq!(error.parts().message, message);
    assert_eq!(
        error.parts().app_text,
        "Invalid settings update at app.historyEnabled: "
    );
    assert_eq!(error.parts().detail.as_deref(), Some(tail));
    assert_eq!(error.rendered(), format!("[unknown] Error: {message}"));
    assert!(
        !h.dir.has_file("settings.json"),
        "case {payload} keeps settings unwritten"
    );
}

fn enabled_in_settings(h: &CoreHarness) -> Value {
    let file: Value =
        serde_json::from_str(&h.dir.settings_text()).expect("settings written as json");
    file["app"]["historyEnabled"].clone()
}

#[test]
fn toggle_enabled_absent_is_rejected_by_the_settings_store_without_saving() {
    let h = core_harness();
    expect_rejected(&h, &json!({}), "must be true or false");
}

#[test]
fn toggle_enabled_null_is_rejected_by_the_settings_store_without_saving() {
    let h = core_harness();
    expect_rejected(&h, &json!({"enabled": null}), "must be true or false");
}

#[test]
fn toggle_enabled_string_is_rejected_by_the_settings_store_without_saving() {
    let h = core_harness();
    expect_rejected(&h, &json!({"enabled": "s"}), "must be true or false");
}

#[test]
fn toggle_enabled_number_is_rejected_by_the_settings_store_without_saving() {
    let h = core_harness();
    expect_rejected(&h, &json!({"enabled": 42}), "must be true or false");
}

#[test]
fn toggle_enabled_array_is_rejected_by_the_settings_store_without_saving() {
    let h = core_harness();
    expect_rejected(&h, &json!({"enabled": [1]}), "must be true or false");
}

#[test]
fn toggle_enabled_object_is_rejected_by_the_settings_store_without_saving() {
    let h = core_harness();
    expect_rejected(&h, &json!({"enabled": {"a": 1}}), "must be true or false");
}

#[test]
fn toggle_enabled_true_persists_the_flag_and_keeps_add_enabled() {
    let h = core_harness();
    toggle(&h.core, json!({"enabled": true})).expect("boolean accepted");
    assert_eq!(enabled_in_settings(&h), json!(true));
    assert!(add_default(&h.core).is_some());
}

#[test]
fn toggle_enabled_false_persists_the_flag_and_gates_add() {
    let h = core_harness();
    toggle(&h.core, json!({"enabled": false})).expect("boolean accepted");
    assert_eq!(enabled_in_settings(&h), json!(false));
    assert!(add_default(&h.core).is_none());
    assert_eq!(listed_ids(&h.core), Vec::<String>::new());
}

#[test]
fn toggle_enabled_true_reopens_add_after_false() {
    let h = core_harness();
    toggle(&h.core, json!({"enabled": false})).expect("false accepted");
    toggle(&h.core, json!({"enabled": true})).expect("true accepted");
    assert_eq!(enabled_in_settings(&h), json!(true));
    assert!(add_default(&h.core).is_some());
}
