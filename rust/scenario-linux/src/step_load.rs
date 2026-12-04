use serde_json::{Map, Value};

use crate::scenario::{Step, StepTarget};

pub(crate) fn load_fail(message: &str) -> String {
    format!("scenario load: {message}")
}

pub(crate) fn object_of<'a>(
    value: &'a Value,
    where_: &str,
) -> Result<&'a Map<String, Value>, String> {
    value
        .as_object()
        .ok_or_else(|| load_fail(&format!("{where_} must be an object")))
}

pub(crate) fn check_keys(
    record: &Map<String, Value>,
    allowed: &[&str],
    where_: &str,
) -> Result<(), String> {
    for key in record.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(load_fail(&format!("{where_}: unknown field \"{key}\"")));
        }
    }
    Ok(())
}

pub(crate) fn string_of(value: Option<&Value>, where_: &str) -> Result<String, String> {
    value
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| load_fail(&format!("{where_} must be a string")))
}

pub(crate) fn boolean_of(value: Option<&Value>, where_: &str) -> Result<bool, String> {
    value
        .and_then(Value::as_bool)
        .ok_or_else(|| load_fail(&format!("{where_} must be a boolean")))
}

pub(crate) fn integer_of(value: Option<&Value>, where_: &str, minimum: i64) -> Result<i64, String> {
    value
        .and_then(Value::as_i64)
        .filter(|number| *number >= minimum)
        .ok_or_else(|| load_fail(&format!("{where_} must be an integer >= {minimum}")))
}

pub(crate) fn string_array_of(value: Option<&Value>, where_: &str) -> Result<Vec<String>, String> {
    let list = value
        .and_then(Value::as_array)
        .ok_or_else(|| load_fail(&format!("{where_} must be an array")))?;
    list.iter()
        .enumerate()
        .map(|(index, entry)| {
            entry
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| load_fail(&format!("{where_}[{index}] must be a string")))
        })
        .collect()
}

pub(crate) fn parse_target(value: &Value, where_: &str) -> Result<StepTarget, String> {
    let record = object_of(value, where_)?;
    check_keys(record, ["role", "name"].as_slice(), where_)?;
    Ok(StepTarget {
        role: string_of(record.get("role"), &format!("{where_}.role"))?,
        name: string_of(record.get("name"), &format!("{where_}.name"))?,
    })
}

fn parse_step_target(
    record: &Map<String, Value>,
    key: &str,
    where_: &str,
) -> Result<StepTarget, String> {
    parse_target(
        record.get(key).unwrap_or(&Value::Null),
        &format!("{where_}.{key}"),
    )
}

pub(crate) fn build_step(
    verb: &str,
    record: &Map<String, Value>,
    where_: &str,
) -> Result<Step, String> {
    Ok(match verb {
        "launch" => Step::Launch {
            fresh: boolean_of(record.get("fresh"), "launch.fresh")?,
        },
        "restart" => Step::Restart,
        "configure-provider" => Step::ConfigureProvider {
            payload: object_of(
                record.get("payload").unwrap_or(&Value::Null),
                "configure-provider.payload",
            )?
            .clone(),
        },
        "switch-provider" => Step::SwitchProvider {
            id: string_of(record.get("id"), "switch-provider.id")?,
        },
        "type" => Step::Type {
            into: parse_step_target(record, "into", where_)?,
            text: string_of(record.get("text"), "type.text")?,
        },
        "press" => Step::Press {
            target: parse_step_target(record, "target", where_)?,
        },
        "press-key" => Step::PressKey {
            key: string_of(record.get("key"), "press-key.key")?,
            modifiers: string_array_of(record.get("modifiers"), "press-key.modifiers")?,
        },
        "select" => Step::Select {
            target: parse_step_target(record, "target", where_)?,
            option: string_of(record.get("option"), "select.option")?,
        },
        "clipboard-set" => Step::ClipboardSet {
            text: string_of(record.get("text"), "clipboard-set.text")?,
        },
        "pick-file" => Step::PickFile {
            fixture: string_of(record.get("fixture"), "pick-file.fixture")?,
        },
        "wait-for" => Step::WaitFor {
            wait: crate::scenario_load::parse_wait(record, where_)?,
        },
        "expect-text" => Step::ExpectText {
            target: match record.get("target") {
                None => None,
                Some(_) => Some(parse_step_target(record, "target", where_)?),
            },
            text: string_of(record.get("text"), "expect-text.text")?,
        },
        "expect-value" => Step::ExpectValue {
            target: parse_step_target(record, "target", where_)?,
            value: string_of(record.get("value"), "expect-value.value")?,
        },
        "expect-enabled" => Step::ExpectEnabled {
            target: parse_step_target(record, "target", where_)?,
            enabled: boolean_of(record.get("enabled"), "expect-enabled.enabled")?,
            reason: record
                .get("reason")
                .map(|value| string_of(Some(value), "expect-enabled.reason"))
                .transpose()?
                .unwrap_or_default(),
        },
        "expect-absent" => Step::ExpectAbsent {
            target: parse_step_target(record, "target", where_)?,
        },
        "expect-history-rows" => Step::ExpectHistoryRows {
            count: u64::try_from(integer_of(
                record.get("count"),
                "expect-history-rows.count",
                0,
            )?)
            .map_err(|_| load_fail("expect-history-rows.count must not be negative"))?,
        },
        "expect-file-exists" => Step::ExpectFileExists {
            name: string_of(record.get("name"), "expect-file-exists.name")?,
        },
        _ => return Err(load_fail(&format!("{where_}: unknown verb \"{verb}\""))),
    })
}
