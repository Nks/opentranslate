use super::{
    DifferenceApply, DifferenceCheck, RecordedDifference, difference_outcome, parse_differences,
    validate_difference_scenarios, validate_differences,
};
use crate::scenario::{Scenario, StepTarget, parse_scenarios};
use serde_json::Value;

const GOOD_CHECK: &str =
    r#"{ "role": "button", "name": "Translation copied", "description": "Copied" }"#;

const SAVED_CHECK: &str =
    r#"{ "settings-key": "providers.libretranslate.endpoint", "value": "<fake>" }"#;

fn value(text: &str) -> Value {
    serde_json::from_str(text).expect("test json valid")
}

fn parse_list(text: &str) -> Result<Vec<RecordedDifference>, String> {
    parse_differences(Some(&value(text)))
}

fn difference_text(step: u64) -> String {
    format!(r#"[{{ "scenario": "main-08", "step": {step}, "map": "m", "check": {GOOD_CHECK} }}]"#)
}

fn difference_with_step(step: &str) -> String {
    format!(r#"[{{ "scenario": "x", "step": {step}, "map": "m", "check": {GOOD_CHECK} }}]"#)
}

fn scenario_with_steps(id: &str, count: usize) -> Scenario {
    let step = r#"{ "do": "restart" }"#;
    let steps = vec![step; count].join(",");
    let text = format!(
        r#"[{{ "id": "{id}", "title": "t", "spec": "1", "sources": [], "tags": [], "steps": [{steps}] }}]"#
    );
    let mut scenarios = parse_scenarios(&text, "test.json").expect("scenario valid");
    scenarios.remove(0)
}

#[test]
fn parses_difference_entries() {
    let list = parse_list(&format!(
        r#"[{{ "scenario": "main-08", "step": 8, "map": "rust/MAP.md: Main output footer", "check": {GOOD_CHECK} }}]"#
    ))
    .expect("entry valid");
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].scenario, "main-08");
    assert_eq!(list[0].step, 8);
    assert_eq!(list[0].map, "rust/MAP.md: Main output footer");
    assert_eq!(
        list[0].check,
        DifferenceCheck::Description {
            target: StepTarget {
                role: "button".to_owned(),
                name: "Translation copied".to_owned(),
            },
            description: "Copied".to_owned(),
        }
    );
}

#[test]
fn parses_saved_setting_check_entries() {
    let list = parse_list(&format!(
        r#"[{{ "scenario": "settings-26", "step": 6, "map": "rust/MAP.md: Settings > Providers endpoint entry", "check": {SAVED_CHECK} }}]"#
    ))
    .expect("entry valid");
    assert_eq!(
        list[0].check,
        DifferenceCheck::SavedSetting {
            key: "providers.libretranslate.endpoint".to_owned(),
            value: "<fake>".to_owned(),
        }
    );
    let check = list[0].check.to_value();
    assert_eq!(
        check["settings-key"],
        Value::String("providers.libretranslate.endpoint".to_owned())
    );
    assert_eq!(check["value"], Value::String("<fake>".to_owned()));
    assert!(check.get("role").is_none());
}

#[test]
fn text_checks_are_not_part_of_the_binding_language() {
    assert!(
        parse_list(
            r#"[{ "scenario": "d", "step": 0, "map": "m", "check": { "text": "any copy" } }]"#
        )
        .is_err()
    );
    assert!(
        parse_list(r#"[{ "scenario": "d", "step": 0, "map": "m", "check": { "text": "x", "role": "label" } }]"#).is_err()
    );
}

#[test]
fn description_check_value_keeps_role_name_and_description() {
    let list = parse_list(&format!(
        r#"[{{ "scenario": "main-08", "step": 8, "map": "m", "check": {GOOD_CHECK} }}]"#
    ))
    .expect("entry valid");
    let check = list[0].check.to_value();
    assert_eq!(check["role"], Value::String("button".to_owned()));
    assert_eq!(
        check["name"],
        Value::String("Translation copied".to_owned())
    );
    assert_eq!(check["description"], Value::String("Copied".to_owned()));
    assert!(check.get("settings-key").is_none());
}

#[test]
fn rejects_saved_setting_check_malformations() {
    assert!(
        parse_list(
            r#"[{ "scenario": "x", "step": 0, "map": "m", "check": { "settings-key": "a.b" } }]"#
        )
        .is_err()
    );
    assert!(
        parse_list(r#"[{ "scenario": "x", "step": 0, "map": "m", "check": { "value": "v" } }]"#)
            .is_err()
    );
    assert!(
        parse_list(r#"[{ "scenario": "x", "step": 0, "map": "m", "check": { "settings-key": "a.b", "value": "" } }]"#).is_err()
    );
    assert!(
        parse_list(r#"[{ "scenario": "x", "step": 0, "map": "m", "check": { "settings-key": "a.b", "value": "v", "extra": 1 } }]"#).is_err()
    );
    assert!(
        parse_list(r#"[{ "scenario": "x", "step": 0, "map": "m", "check": { "settings-key": "a.b", "value": "v", "description": "d" } }]"#).is_err()
    );
    assert!(
        parse_list(r#"[{ "scenario": "x", "step": 0, "map": "m", "check": { "settings-key": "a.b", "value": 7 } }]"#).is_err()
    );
}

#[test]
fn accepts_missing_or_empty_differences() {
    assert!(parse_differences(None).is_ok_and(|list| list.is_empty()));
    assert!(parse_list("[]").is_ok_and(|list| list.is_empty()));
}

#[test]
fn rejects_malformed_difference_entries() {
    assert!(
        parse_list(r#"[{ "scenario": "x", "step": 0, "check": { "role": "button", "name": "n", "description": "d" } }]"#).is_err()
    );
    assert!(parse_list(&difference_with_step("-1")).is_err());
    assert!(parse_list(&difference_with_step("\"0\"")).is_err());
    assert!(
        parse_list(r#"[{ "scenario": "", "step": 0, "map": "m", "check": { "role": "button", "name": "n", "description": "d" } }]"#).is_err()
    );
    assert!(
        parse_list(r#"[{ "scenario": "x", "step": 0, "map": "", "check": { "role": "button", "name": "n", "description": "d" } }]"#).is_err()
    );
    assert!(
        parse_list(r#"[{ "scenario": "x", "step": 0, "map": "m", "check": { "role": "button", "name": "", "description": "d" } }]"#).is_err()
    );
    assert!(
        parse_list(r#"[{ "scenario": "x", "step": 0, "map": "m", "check": { "role": "button", "name": "n", "description": "" } }]"#).is_err()
    );
    assert!(
        parse_list(r#"[{ "scenario": "x", "step": 0, "map": "m", "check": { "role": "", "name": "n", "description": "d" } }]"#).is_err()
    );
    assert!(
        parse_list(r#"[{ "scenario": "x", "step": 0, "map": "m", "check": { "role": "b", "name": "n", "description": "d", "extra": true } }]"#).is_err()
    );
    assert!(parse_list(r#"[{ "scenario": "x", "step": 0, "map": "m" }]"#).is_err());
    assert!(parse_list(r#"[{ "scenario": "x", "step": 0, "map": "m", "check": {} }]"#).is_err());
    assert!(
        parse_list(r#"[{ "scenario": "x", "step": 0, "map": "m", "check": { "role": "b", "name": "n", "description": "d" }, "nope": 1 }]"#).is_err()
    );
    assert!(parse_list("{}").is_err());
    assert!(parse_list(r#"[["x"]]"#).is_err());
}

#[test]
fn rejects_duplicate_scenario_step_entries() {
    let entry =
        format!(r#"{{ "scenario": "main-08", "step": 8, "map": "m", "check": {GOOD_CHECK} }}"#);
    let error = parse_list(&format!("[{entry}, {entry}]")).expect_err("duplicate rejected");
    assert!(error.contains("duplicate"), "{error}");
}

#[test]
fn validation_reports_missing_step() {
    let list = parse_list(&difference_text(9)).expect("entry parses");
    let error = validate_differences(&list, &[scenario_with_steps("main-08", 9)])
        .expect_err("missing step fails");
    assert!(
        error.contains("stale") && error.contains("step 9"),
        "{error}"
    );
}

#[test]
fn validation_accepts_in_range_steps_and_ignores_absent_scenarios() {
    let list = parse_list(&format!(
        r#"[{{ "scenario": "main-08", "step": 8, "map": "m", "check": {GOOD_CHECK} }},
            {{ "scenario": "elsewhere", "step": 99, "map": "m", "check": {GOOD_CHECK} }}]"#
    ))
    .expect("entries parse");
    validate_differences(&list, &[scenario_with_steps("main-08", 9)]).expect("valid");
}

#[test]
fn difference_scenario_ids_must_exist_among_all_known_ids() {
    let list = parse_list(&difference_text(8)).expect("entry parses");
    let error = validate_difference_scenarios(&list, &["other".to_owned()])
        .expect_err("unknown scenario id fails");
    assert!(
        error.contains("unknown scenario") && error.contains("main-08"),
        "{error}"
    );
    validate_difference_scenarios(
        &list,
        &[
            "other".to_owned(),
            "main-08".to_owned(),
            "main-07".to_owned(),
        ],
    )
    .expect("known id accepted even outside the loaded group");
}

#[test]
fn original_passing_after_replacement_makes_difference_stale() {
    let outcome = difference_outcome("main-08", 8, "MAP row", Ok(()), &Ok(()));
    match outcome {
        DifferenceApply::Stale(reason) => {
            assert!(reason.contains("stale"), "{reason}");
            assert!(reason.contains("MAP row"), "{reason}");
        }
        other => panic!("expected stale, got {other:?}"),
    }
}

#[test]
fn replacement_pass_with_original_failure_applies_difference() {
    let outcome = difference_outcome("main-08", 8, "m", Ok(()), &Err("timed out".to_owned()));
    assert_eq!(outcome, DifferenceApply::Pass);
}

#[test]
fn replacement_failure_fails_the_step_even_if_the_original_would_pass() {
    let outcome = difference_outcome(
        "main-08",
        8,
        "m",
        Err("description mismatch".to_owned()),
        &Ok(()),
    );
    match outcome {
        DifferenceApply::Failed(reason) => {
            assert!(reason.contains("description mismatch"), "{reason}");
            assert!(
                reason.contains("recorded difference check failed"),
                "{reason}"
            );
        }
        other => panic!("expected failure, got {other:?}"),
    }
}
