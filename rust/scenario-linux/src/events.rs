use serde_json::Value;

use crate::results::{AppliedDifference, ScenarioResult, Status};

pub(crate) fn group_event_pgid(line: &str) -> Option<u32> {
    let rest = line.strip_prefix("EVENT group ")?;
    let value = serde_json::from_str::<Value>(rest).ok()?;
    value
        .get("pgid")
        .and_then(Value::as_u64)
        .and_then(|pgid| u32::try_from(pgid).ok())
}

pub(crate) fn handle_event_line(
    line: &str,
    scenario_id: &str,
    final_record: &mut Option<ScenarioResult>,
) {
    if !line.starts_with("EVENT ") {
        return;
    }
    let rest = &line["EVENT ".len()..];
    let Some((kind, payload)) = rest.split_once(' ') else {
        return;
    };
    let Ok(value) = serde_json::from_str::<Value>(payload) else {
        return;
    };
    match kind {
        "result" => {
            *final_record = Some(parse_result(scenario_id, &value));
        }
        "debug" => {
            let text = value.get("text").and_then(Value::as_str).unwrap_or("");
            eprintln!("{scenario_id} debug: {}", text.replace('\n', "\n  "));
        }
        _ => {}
    }
}

fn parse_result(scenario_id: &str, value: &Value) -> ScenarioResult {
    let status = match value.get("status").and_then(Value::as_str) {
        Some("pass") => Status::Pass,
        _ => Status::Fail,
    };
    let differences = value
        .get("differences")
        .and_then(Value::as_array)
        .map_or_default(|entries| {
            entries
                .iter()
                .filter_map(AppliedDifference::parse)
                .collect()
        });
    ScenarioResult {
        scenario: scenario_id.to_owned(),
        status,
        step: value.get("step").and_then(Value::as_u64),
        reason: value
            .get("reason")
            .and_then(Value::as_str)
            .map(str::to_owned),
        differences,
    }
}

#[cfg(test)]
mod tests {
    use super::{group_event_pgid, handle_event_line};
    use crate::difference::DifferenceCheck;
    use crate::results::{ScenarioResult, Status};
    use crate::scenario::StepTarget;
    use serde_json::json;

    #[test]
    fn group_event_extracts_pgid_only_for_group_lines() {
        assert_eq!(group_event_pgid("EVENT group {\"pgid\":4242}"), Some(4242));
        assert_eq!(group_event_pgid("EVENT result {\"status\":\"pass\"}"), None);
        assert_eq!(group_event_pgid("plain text"), None);
    }

    #[test]
    fn result_line_becomes_final_record() {
        let mut record: Option<ScenarioResult> = None;
        handle_event_line(
            &format!(
                "EVENT result {}",
                json!({ "status": "fail", "step": 3, "reason": "boom" })
            ),
            "x-01",
            &mut record,
        );
        let parsed = record.expect("result captured");
        assert_eq!(parsed.scenario, "x-01");
        assert_eq!(parsed.status, Status::Fail);
        assert_eq!(parsed.step, Some(3));
        assert_eq!(parsed.reason.as_deref(), Some("boom"));
    }

    #[test]
    fn result_line_carries_applied_differences() {
        let mut record: Option<ScenarioResult> = None;
        handle_event_line(
            &format!(
                "EVENT result {}",
                json!({
                    "status": "pass",
                    "differences": [{
                        "scenario": "main-08",
                        "step": 8,
                        "map": "rust/MAP.md: Main output footer",
                        "check": { "role": "button", "name": "Translation copied", "description": "Copied" }
                    }, {
                        "scenario": "settings-26",
                        "step": 6,
                        "map": "rust/MAP.md: Settings > Providers endpoint entry",
                        "check": { "settings-key": "providers.libretranslate.endpoint", "value": "<fake>" }
                    }]
                })
            ),
            "main-08",
            &mut record,
        );
        let parsed = record.expect("result captured");
        assert_eq!(parsed.status, Status::Pass);
        assert_eq!(parsed.differences.len(), 2);
        assert_eq!(parsed.differences[0].scenario, "main-08");
        assert_eq!(parsed.differences[0].step, 8);
        let description_check = DifferenceCheck::Description {
            target: StepTarget {
                role: "button".to_owned(),
                name: "Translation copied".to_owned(),
            },
            description: "Copied".to_owned(),
        };
        assert_eq!(parsed.differences[0].check, description_check);
        let saved_check = DifferenceCheck::SavedSetting {
            key: "providers.libretranslate.endpoint".to_owned(),
            value: "<fake>".to_owned(),
        };
        assert_eq!(parsed.differences[1].check, saved_check);
    }

    #[test]
    fn malformed_difference_entries_are_dropped() {
        let mut record: Option<ScenarioResult> = None;
        handle_event_line(
            &format!(
                "EVENT result {}",
                json!({ "status": "fail", "differences": [{ "nope": 1 }] })
            ),
            "x-01",
            &mut record,
        );
        let parsed = record.expect("result captured");
        assert!(parsed.differences.is_empty());
    }

    #[test]
    fn non_event_and_unknown_lines_are_ignored() {
        let mut record: Option<ScenarioResult> = None;
        handle_event_line("noise", "x-01", &mut record);
        handle_event_line("EVENT step {}", "x-01", &mut record);
        assert!(record.is_none());
    }
}
