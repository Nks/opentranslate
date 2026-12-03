use std::fs;

use opentranslate_core::CloseDecision;
use opentranslate_core::types::settings::{AppSettingsPatch, CloseBehavior, SettingsPatch};

use super::support::{qt_harness, reopen_core};

fn set_close_behavior(harness: &super::support::QtHarness, behavior: CloseBehavior) {
    let patch = SettingsPatch {
        app: Some(AppSettingsPatch {
            close_behavior: Some(behavior),
            ..AppSettingsPatch::default()
        }),
        ..SettingsPatch::default()
    };
    harness.core.settings_update(&patch).unwrap();
}

#[test]
fn quitting_allows_close_with_tray_and_any_behavior() {
    let harness = qt_harness(&[]);
    for behavior in [CloseBehavior::Ask, CloseBehavior::Hide, CloseBehavior::Quit] {
        set_close_behavior(&harness, behavior);
        assert_eq!(
            harness.core.window_close_decision(true, true),
            CloseDecision::Allow,
            "behavior: {behavior:?}"
        );
    }
}

#[test]
fn quitting_allows_close_without_tray() {
    let harness = qt_harness(&[]);
    set_close_behavior(&harness, CloseBehavior::Hide);
    assert_eq!(
        harness.core.window_close_decision(true, false),
        CloseDecision::Allow
    );
}

#[test]
fn missing_tray_allows_close_hiding_or_asking_behaviors() {
    let harness = qt_harness(&[]);
    set_close_behavior(&harness, CloseBehavior::Hide);
    assert_eq!(
        harness.core.window_close_decision(false, false),
        CloseDecision::Allow
    );
    set_close_behavior(&harness, CloseBehavior::Ask);
    assert_eq!(
        harness.core.window_close_decision(false, false),
        CloseDecision::Allow
    );
    set_close_behavior(&harness, CloseBehavior::Quit);
    assert_eq!(
        harness.core.window_close_decision(false, false),
        CloseDecision::Allow
    );
}

#[test]
fn quit_behavior_allows_close() {
    let harness = qt_harness(&[]);
    set_close_behavior(&harness, CloseBehavior::Quit);
    assert_eq!(
        harness.core.window_close_decision(false, true),
        CloseDecision::Allow
    );
}

#[test]
fn hide_behavior_hides() {
    let harness = qt_harness(&[]);
    set_close_behavior(&harness, CloseBehavior::Hide);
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
    set_close_behavior(&harness, CloseBehavior::Ask);
    assert_eq!(
        harness.core.window_close_decision(false, true),
        CloseDecision::Ask
    );
}

#[test]
fn the_decision_reflects_the_written_behavior_without_reading_the_file() {
    let harness = qt_harness(&[]);
    set_close_behavior(&harness, CloseBehavior::Hide);
    assert_eq!(
        harness.core.window_close_decision(false, true),
        CloseDecision::Hide
    );
    let target = harness.dir.path().join("settings.json");
    fs::write(&target, "{not json").expect("settings file replaced with garbage");
    assert_eq!(
        harness.core.window_close_decision(false, true),
        CloseDecision::Hide,
        "the decision answers from the applied behavior, never from disk"
    );
    assert_eq!(
        fs::read_to_string(&target).expect("a decision must not read or quarantine the file"),
        "{not json"
    );
}

#[test]
fn a_rebuilt_core_seeds_the_decision_from_the_stored_behavior() {
    let harness = qt_harness(&[]);
    set_close_behavior(&harness, CloseBehavior::Hide);
    let rebuilt = reopen_core(&harness);
    assert_eq!(
        rebuilt.window_close_decision(false, true),
        CloseDecision::Hide,
        "construction seeds from the loaded settings"
    );
    assert_eq!(
        rebuilt.window_close_decision(true, true),
        CloseDecision::Allow
    );
}
