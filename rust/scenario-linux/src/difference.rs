use serde_json::Value;

use crate::scenario::{Scenario, StepTarget};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DifferenceCheck {
    pub target: StepTarget,
    pub description: String,
}

impl DifferenceCheck {
    #[must_use]
    pub fn to_value(&self) -> Value {
        serde_json::json!({
            "role": self.target.role,
            "name": self.target.name,
            "description": self.description,
        })
    }

    pub(crate) fn from_value(value: &Value) -> Option<Self> {
        let role = value.get("role")?.as_str()?.to_owned();
        let name = value.get("name")?.as_str()?.to_owned();
        let description = value.get("description")?.as_str()?.to_owned();
        Some(Self {
            target: StepTarget { role, name },
            description,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordedDifference {
    pub scenario: String,
    pub step: u64,
    pub map: String,
    pub check: DifferenceCheck,
}

#[derive(Debug, PartialEq)]
pub enum DifferenceApply {
    Pass,
    Stale(String),
    Failed(String),
}

pub fn parse_differences(value: Option<&Value>) -> Result<Vec<RecordedDifference>, String> {
    let Some(value) = value else {
        return Ok(Vec::new());
    };
    let entries = value
        .as_array()
        .ok_or_else(|| "binding: differences must be an array".to_owned())?;
    let mut differences: Vec<RecordedDifference> = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        let difference = parse_difference(entry, index)?;
        if differences.iter().any(|existing| {
            existing.scenario == difference.scenario && existing.step == difference.step
        }) {
            return Err(format!(
                "binding: differences: duplicate entry for {} step {}",
                difference.scenario, difference.step
            ));
        }
        differences.push(difference);
    }
    Ok(differences)
}

fn parse_difference(entry: &Value, index: usize) -> Result<RecordedDifference, String> {
    let where_ = format!("binding: differences[{index}]");
    let record = entry
        .as_object()
        .ok_or_else(|| format!("{where_} must be an object"))?;
    reject_unknown_keys(record, &["scenario", "step", "map", "check"], &where_)?;
    let scenario = required_string(record.get("scenario"), &format!("{where_}.scenario"))?;
    let step = record
        .get("step")
        .and_then(Value::as_u64)
        .ok_or_else(|| format!("{where_}.step must be an integer >= 0"))?;
    let map = required_string(record.get("map"), &format!("{where_}.map"))?;
    let check = parse_check(record.get("check"), &format!("{where_}.check"))?;
    Ok(RecordedDifference {
        scenario,
        step,
        map,
        check,
    })
}

fn parse_check(value: Option<&Value>, where_: &str) -> Result<DifferenceCheck, String> {
    let record = value
        .and_then(Value::as_object)
        .ok_or_else(|| format!("{where_} must be an object"))?;
    reject_unknown_keys(record, &["role", "name", "description"], where_)?;
    let role = required_string(record.get("role"), &format!("{where_}.role"))?;
    let name = required_string(record.get("name"), &format!("{where_}.name"))?;
    let description = required_string(record.get("description"), &format!("{where_}.description"))?;
    Ok(DifferenceCheck {
        target: StepTarget { role, name },
        description,
    })
}

fn reject_unknown_keys(
    record: &serde_json::Map<String, Value>,
    allowed: &[&str],
    where_: &str,
) -> Result<(), String> {
    for key in record.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(format!("{where_}: unknown field \"{key}\""));
        }
    }
    Ok(())
}

fn required_string(value: Option<&Value>, where_: &str) -> Result<String, String> {
    let text = value
        .and_then(Value::as_str)
        .ok_or_else(|| format!("{where_} must be a non-empty string"))?;
    if text.is_empty() {
        return Err(format!("{where_} must be a non-empty string"));
    }
    Ok(text.to_owned())
}

pub fn validate_difference_scenarios(
    differences: &[RecordedDifference],
    known_ids: &[String],
) -> Result<(), String> {
    for difference in differences {
        if !known_ids.iter().any(|known| known == &difference.scenario) {
            return Err(format!(
                "binding: recorded difference names unknown scenario \"{}\": no scenario file under tests/parity/scenarios contains that id",
                difference.scenario
            ));
        }
    }
    Ok(())
}

pub fn validate_differences(
    differences: &[RecordedDifference],
    scenarios: &[Scenario],
) -> Result<(), String> {
    for difference in differences {
        let Some(scenario) = scenarios
            .iter()
            .find(|entry| entry.id == difference.scenario)
        else {
            continue;
        };
        let Ok(step_count) = u64::try_from(scenario.steps.len()) else {
            continue;
        };
        if difference.step >= step_count {
            return Err(format!(
                "binding: recorded difference for {} step {} is stale: the scenario has {step_count} steps and step indices run 0..{step_count}",
                difference.scenario, difference.step
            ));
        }
    }
    Ok(())
}

#[must_use]
pub fn difference_outcome(
    scenario: &str,
    step: u64,
    map: &str,
    replacement: Result<(), String>,
    original: &Result<(), String>,
) -> DifferenceApply {
    if let Err(error) = replacement {
        return DifferenceApply::Failed(format!(
            "{scenario} step {step} failed: recorded difference check failed: {error}"
        ));
    }
    if original.is_ok() {
        return DifferenceApply::Stale(format!(
            "{scenario} step {step}: recorded difference is stale, the original check passed on Linux ({map}); remove or update the entry in the Linux binding"
        ));
    }
    DifferenceApply::Pass
}

#[cfg(test)]
#[path = "difference_tests.rs"]
mod tests;
