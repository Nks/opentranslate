use opentranslate_core::CloseDecision;
use serde_json::json;

use super::support::qt_harness;
use crate::core_support::patch;

fn set_close_behavior(harness: &super::support::QtHarness, behavior: &str) {
    harness
        .core
        .settings_update(&patch(json!({ "closeBehavior": behavior })))
        .unwrap();
}

#[test]
fn quitting_allows_close_with_tray_and_any_behavior() {
    let harness = qt_harness(&[]);
    for behavior in ["ask", "hide", "quit"] {
        set_close_behavior(&harness, behavior);
        assert_eq!(
            harness.core.window_close_decision(true, true),
            CloseDecision::Allow,
            "behavior: {behavior}"
        );
    }
}

#[test]
fn quitting_allows_close_without_tray() {
    let harness = qt_harness(&[]);
    set_close_behavior(&harness, "hide");
    assert_eq!(
        harness.core.window_close_decision(true, false),
        CloseDecision::Allow
    );
}

#[test]
fn missing_tray_allows_close_hiding_or_asking_behaviors() {
    let harness = qt_harness(&[]);
    set_close_behavior(&harness, "hide");
    assert_eq!(
        harness.core.window_close_decision(false, false),
        CloseDecision::Allow
    );
    set_close_behavior(&harness, "ask");
    assert_eq!(
        harness.core.window_close_decision(false, false),
        CloseDecision::Allow
    );
    set_close_behavior(&harness, "quit");
    assert_eq!(
        harness.core.window_close_decision(false, false),
        CloseDecision::Allow
    );
}

#[test]
fn quit_behavior_allows_close() {
    let harness = qt_harness(&[]);
    set_close_behavior(&harness, "quit");
    assert_eq!(
        harness.core.window_close_decision(false, true),
        CloseDecision::Allow
    );
}

#[test]
fn hide_behavior_hides() {
    let harness = qt_harness(&[]);
    set_close_behavior(&harness, "hide");
    assert_eq!(
        harness.core.window_close_decision(false, true),
        CloseDecision::Hide
    );
}

#[test]
fn ask_behavior_asks_and_the_default_behavior_asks() {
    let harness = qt_harness(&[]);
    assert_eq!(
        harness.core.window_close_decision(false, true),
        CloseDecision::Ask
    );
    set_close_behavior(&harness, "ask");
    assert_eq!(
        harness.core.window_close_decision(false, true),
        CloseDecision::Ask
    );
}
