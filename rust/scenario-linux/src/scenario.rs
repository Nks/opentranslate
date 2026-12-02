use serde_json::{Map, Value};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepTarget {
    pub role: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WaitSpec {
    Text(String),
    Target(StepTarget),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    Launch {
        fresh: bool,
    },
    Restart,
    ConfigureProvider {
        payload: Map<String, Value>,
    },
    SwitchProvider {
        id: String,
    },
    Type {
        into: StepTarget,
        text: String,
    },
    Press {
        target: StepTarget,
    },
    PressKey {
        key: String,
        modifiers: Vec<String>,
    },
    Select {
        target: StepTarget,
        option: String,
    },
    ClipboardSet {
        text: String,
    },
    PickFile {
        fixture: String,
    },
    WaitFor {
        wait: WaitSpec,
    },
    ExpectText {
        target: Option<StepTarget>,
        text: String,
    },
    ExpectValue {
        target: StepTarget,
        value: String,
    },
    ExpectEnabled {
        target: StepTarget,
        enabled: bool,
        reason: String,
    },
    ExpectAbsent {
        target: StepTarget,
    },
    ExpectHistoryRows {
        count: u64,
    },
    ExpectFileExists {
        name: String,
    },
}

#[derive(Clone, Debug)]
pub struct FakeRoute {
    pub pattern: String,
    pub status: u16,
    pub headers: Map<String, Value>,
    pub body: Option<Value>,
    pub times: Option<i64>,
    pub delay_ms: Option<i64>,
    pub gzip: bool,
    pub raw: bool,
}

#[derive(Clone, Debug)]
pub struct Scenario {
    pub id: String,
    pub title: String,
    pub tags: Vec<String>,
    pub routes: Vec<FakeRoute>,
    pub steps: Vec<Step>,
}

use crate::scenario_load::parse_scenario;

pub fn parse_scenarios(text: &str, source_name: &str) -> Result<Vec<Scenario>, String> {
    let parsed: Value = serde_json::from_str(text)
        .map_err(|error| format!("scenario load: {source_name} is not valid JSON: {error}"))?;
    let entries = parsed
        .as_array()
        .ok_or_else(|| format!("scenario load: {source_name} must be an array of scenarios"))?;
    let mut scenarios = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        scenarios.push(parse_scenario(entry, &format!("{source_name}[{index}]"))?);
    }
    Ok(scenarios)
}
