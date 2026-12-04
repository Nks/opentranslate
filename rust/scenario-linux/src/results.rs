use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use crate::difference::DifferenceCheck;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    Pass,
    Fail,
    Skip,
}

impl Status {
    #[must_use]
    pub fn label(&self) -> &'static str {
        match self {
            Self::Pass => "pass",
            Self::Fail => "fail",
            Self::Skip => "skip",
        }
    }
}

#[derive(Clone, Debug)]
pub struct AppliedDifference {
    pub scenario: String,
    pub step: u64,
    pub map: String,
    pub check: DifferenceCheck,
}

impl AppliedDifference {
    #[must_use]
    pub fn to_value(&self) -> Value {
        json!({
            "scenario": self.scenario,
            "step": self.step,
            "map": self.map,
            "check": self.check.to_value(),
        })
    }

    pub(crate) fn parse(value: &Value) -> Option<Self> {
        Some(Self {
            scenario: value.get("scenario")?.as_str()?.to_owned(),
            step: value.get("step")?.as_u64()?,
            map: value.get("map")?.as_str()?.to_owned(),
            check: DifferenceCheck::from_value(value.get("check")?)?,
        })
    }
}

#[derive(Clone, Debug)]
pub struct ScenarioResult {
    pub scenario: String,
    pub status: Status,
    pub step: Option<u64>,
    pub reason: Option<String>,
    pub differences: Vec<AppliedDifference>,
}

impl ScenarioResult {
    #[must_use]
    pub fn to_value(&self) -> Value {
        json!({
            "scenario": self.scenario,
            "app": "linux",
            "status": self.status.label(),
            "step": self.step,
            "reason": self.reason,
            "differences": self
                .differences
                .iter()
                .map(AppliedDifference::to_value)
                .collect::<Vec<Value>>(),
        })
    }
}

#[must_use]
pub fn failed_count(results: &[ScenarioResult]) -> usize {
    results
        .iter()
        .filter(|entry| entry.status == Status::Fail)
        .count()
}

#[must_use]
pub fn summarize(results: &[ScenarioResult]) -> String {
    let pass = results
        .iter()
        .filter(|entry| entry.status == Status::Pass)
        .count();
    let fail = failed_count(results);
    let skip = results
        .iter()
        .filter(|entry| entry.status == Status::Skip)
        .count();
    format!(
        "scenarios={} pass={pass} fail={fail} skip={skip}",
        results.len()
    )
}

#[must_use]
pub fn run_id_from_env(env_value: Option<String>, timestamp_ms: u64) -> String {
    match env_value {
        Some(value) if !value.is_empty() => value,
        _ => timestamp_run_id(timestamp_ms),
    }
}

#[must_use]
pub fn timestamp_run_id(timestamp_ms: u64) -> String {
    let seconds = i64::try_from(timestamp_ms / 1000).unwrap_or(i64::MAX);
    let days = seconds.div_euclid(86_400);
    let rest = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}-{:02}-{:02}",
        rest / 3600,
        (rest % 3600) / 60,
        rest % 60
    )
}

#[must_use]
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[must_use]
pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or_default(|elapsed| u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX))
}

pub fn write_results(path: &Path, results: &[ScenarioResult]) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| "results path has no parent".to_owned())?;
    fs::create_dir_all(parent).map_err(|error| format!("results dir: {error}"))?;
    let values: Vec<Value> = results.iter().map(ScenarioResult::to_value).collect();
    let text = serde_json::to_string_pretty(&Value::Array(values))
        .map_err(|error| format!("results json: {error}"))?;
    fs::write(path, format!("{text}\n")).map_err(|error| format!("results write: {error}"))
}

#[must_use]
pub fn default_results_path(root: &Path, run_id: &str) -> PathBuf {
    root.join("tests/parity/results")
        .join(run_id)
        .join("linux.json")
}

#[cfg(test)]
mod tests {
    use super::{
        AppliedDifference, ScenarioResult, Status, failed_count, run_id_from_env, summarize,
        timestamp_run_id,
    };
    use crate::difference::DifferenceCheck;
    use crate::scenario::StepTarget;
    use serde_json::json;

    fn record(status: Status) -> ScenarioResult {
        ScenarioResult {
            scenario: "s".to_owned(),
            status,
            step: None,
            reason: None,
            differences: Vec::new(),
        }
    }

    fn applied_difference() -> AppliedDifference {
        AppliedDifference {
            scenario: "main-08".to_owned(),
            step: 8,
            map: "rust/MAP.md: Main output footer".to_owned(),
            check: DifferenceCheck::Description {
                target: StepTarget {
                    role: "button".to_owned(),
                    name: "Translation copied".to_owned(),
                },
                description: "Copied".to_owned(),
            },
        }
    }

    #[test]
    fn result_value_lists_applied_differences() {
        let mut passed = record(Status::Pass);
        passed.differences.push(applied_difference());
        let value = passed.to_value();
        let entries = value["differences"].as_array().expect("differences array");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0]["scenario"], json!("main-08"));
        assert_eq!(entries[0]["step"], json!(8));
        assert_eq!(entries[0]["map"], json!("rust/MAP.md: Main output footer"));
        assert_eq!(entries[0]["check"]["role"], json!("button"));
        assert_eq!(entries[0]["check"]["name"], json!("Translation copied"));
        assert_eq!(entries[0]["check"]["description"], json!("Copied"));
    }

    #[test]
    fn result_without_differences_carries_empty_list() {
        assert_eq!(record(Status::Pass).to_value()["differences"], json!([]));
    }

    #[test]
    fn summarize_counts_statuses() {
        let line = summarize(&[
            record(Status::Pass),
            record(Status::Pass),
            record(Status::Fail),
            record(Status::Skip),
        ]);
        assert_eq!(line, "scenarios=4 pass=2 fail=1 skip=1");
    }

    #[test]
    fn failed_count_ignores_passes_and_skips() {
        assert_eq!(failed_count(&[]), 0);
        assert_eq!(
            failed_count(&[
                record(Status::Pass),
                record(Status::Skip),
                record(Status::Pass)
            ]),
            0
        );
        assert_eq!(
            failed_count(&[
                record(Status::Pass),
                record(Status::Fail),
                record(Status::Skip),
                record(Status::Fail),
            ]),
            2
        );
    }

    #[test]
    fn run_id_prefers_env() {
        assert_eq!(
            run_id_from_env(Some("custom".to_owned()), 0),
            "custom".to_owned()
        );
        assert_eq!(
            run_id_from_env(Some(String::new()), 1_700_000_000_000),
            timestamp_run_id(1_700_000_000_000)
        );
    }

    #[test]
    fn timestamp_run_id_is_iso_like_without_colons() {
        let id = timestamp_run_id(0);
        assert_eq!(id, "1970-01-01T00-00-00");
    }
}
