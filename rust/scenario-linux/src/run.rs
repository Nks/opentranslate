use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use tokio::signal::unix::{SignalKind, signal};

use crate::appctl::Xvfb;
use crate::binding::Binding;
use crate::difference::validate_difference_scenarios;
use crate::gating;
use crate::lane::supervise_lane;
use crate::results::{self, ScenarioResult, Status};
use crate::rundir::TempRunDir;
use crate::scenario::{Scenario, parse_scenarios};
use crate::teardown::GroupLedger;

pub struct RunOptions {
    pub root: PathBuf,
    pub group_file: PathBuf,
    pub include: Vec<String>,
    pub app_bin: PathBuf,
    pub fake_provider_bin: PathBuf,
    pub bindings_file: PathBuf,
    pub results_path: PathBuf,
    pub dbus_binary: String,
    pub dump_steps: bool,
}

pub async fn run(options: RunOptions) -> Result<(), String> {
    let temp = TempRunDir::new()?;
    let ledger = GroupLedger::new();
    let mut interrupt =
        signal(SignalKind::interrupt()).map_err(|error| format!("cannot watch SIGINT: {error}"))?;
    let mut terminate = signal(SignalKind::terminate())
        .map_err(|error| format!("cannot watch SIGTERM: {error}"))?;
    let work = run_all(&options, &temp, &ledger);
    tokio::pin!(work);
    tokio::select! {
        outcome = &mut work => outcome,
        _ = interrupt.recv() => {
            Err("run aborted by SIGINT: supervisor groups, display and temp lane are being torn down".to_owned())
        }
        _ = terminate.recv() => {
            Err("run aborted by SIGTERM: supervisor groups, display and temp lane are being torn down".to_owned())
        }
    }
}

async fn run_all(
    options: &RunOptions,
    temp: &TempRunDir,
    ledger: &GroupLedger,
) -> Result<(), String> {
    if !options.fake_provider_bin.exists() {
        return Err(format!(
            "fake provider binary is missing: {}",
            options.fake_provider_bin.display()
        ));
    }
    let raw_text = std::fs::read_to_string(&options.group_file)
        .map_err(|error| format!("cannot read {}: {error}", options.group_file.display()))?;
    let scenarios = parse_scenarios(&raw_text, &file_name(&options.group_file))?;
    let raw: Vec<Value> = serde_json::from_str(&raw_text)
        .map_err(|error| format!("group file not an array: {error}"))?;
    let binding_text = std::fs::read_to_string(&options.bindings_file).unwrap_or_else(|_| {
        eprintln!(
            "scenario-runner: no binding file at {}, running with empty bindings",
            options.bindings_file.display()
        );
        "{\"targets\":{},\"texts\":{}}".to_owned()
    });
    let binding =
        Binding::parse(&binding_text).map_err(|error| format!("scenario run: {error}"))?;
    let known_ids = known_scenario_ids(&options.root)?;
    validate_difference_scenarios(&binding.differences, &known_ids)
        .map_err(|error| format!("scenario run: {error}"))?;
    binding
        .validate_against(&scenarios)
        .map_err(|error| format!("scenario run: {error}"))?;
    let mut records = Vec::new();
    for (index, scenario) in scenarios.iter().enumerate() {
        if !include_matches(&options.include, &scenario.id) {
            continue;
        }
        let raw_scenario = raw.get(index).cloned().unwrap_or(Value::Null);
        let record = run_one(
            options,
            temp,
            ledger,
            &binding_text,
            scenario,
            &raw_scenario,
        )
        .await;
        println!(
            "{}: {}{}",
            record.scenario,
            record.status.label(),
            record
                .reason
                .as_ref()
                .map_or(String::new(), |reason| format!(" ({reason})"))
        );
        records.push(record);
    }
    results::write_results(&options.results_path, &records)?;
    println!("{}", results::summarize(&records));
    let failures = results::failed_count(&records);
    if failures > 0 {
        return Err(format!(
            "run finished with {failures} failed scenario(s), see {}",
            options.results_path.display()
        ));
    }
    Ok(())
}

fn known_scenario_ids(root: &Path) -> Result<Vec<String>, String> {
    let dir = root.join("tests/parity/scenarios");
    let entries = std::fs::read_dir(&dir)
        .map_err(|error| format!("scenario run: cannot read {}: {error}", dir.display()))?;
    let mut files: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    files.sort();
    let mut ids = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(&file)
            .map_err(|error| format!("scenario run: cannot read {}: {error}", file.display()))?;
        let parsed = parse_scenarios(&text, &file_name(&file))?;
        ids.extend(parsed.iter().map(|entry| entry.id.clone()));
    }
    Ok(ids)
}

fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

fn include_matches(include: &[String], id: &str) -> bool {
    include.is_empty()
        || include.iter().any(|pattern| {
            pattern
                .strip_suffix('*')
                .map_or(pattern == id, |prefix| id.starts_with(prefix))
        })
}

async fn run_one(
    options: &RunOptions,
    temp: &TempRunDir,
    ledger: &GroupLedger,
    binding_text: &str,
    scenario: &Scenario,
    raw_scenario: &Value,
) -> ScenarioResult {
    let fixtures_dir = options.root.join("tests/parity/scenario-runner/fixtures");
    if let Some(reason) = gating::skip_reason(scenario, &fixtures_dir) {
        return ScenarioResult {
            scenario: scenario.id.clone(),
            status: Status::Skip,
            step: None,
            reason: Some(reason),
            differences: Vec::new(),
        };
    }
    let lane = temp.path().join(&scenario.id);
    if let Err(error) = std::fs::create_dir_all(lane.join("xdg")) {
        return failed(&scenario.id, format!("cannot create lane dir: {error}"));
    }
    let binding_value: Value = serde_json::from_str(binding_text).unwrap_or(Value::Null);
    let spec = json!({
        "scenario": raw_scenario,
        "binding": binding_value,
        "dumpSteps": options.dump_steps,
        "paths": {
            "app": options.app_bin.to_string_lossy(),
            "fake_provider": options.fake_provider_bin.to_string_lossy(),
            "xdg": lane.join("xdg").to_string_lossy(),
            "fixtures": options
                .root
                .join("tests/parity/scenario-runner/fixtures")
                .to_string_lossy(),
        },
    });
    let spec_path = lane.join("spec.json");
    if let Err(error) = write_file(&spec_path, &spec.to_string()) {
        let _ = std::fs::remove_dir_all(&lane);
        return failed(&scenario.id, error);
    }
    let mut xvfb = match Xvfb::start("Xvfb", &temp.tag()).await {
        Ok(xvfb) => xvfb,
        Err(error) => {
            let _ = std::fs::remove_dir_all(&lane);
            return failed(&scenario.id, error);
        }
    };
    let display = format!(":{}", xvfb.display);
    let xvfb_pgid = xvfb.pgid();
    ledger.register(xvfb_pgid);
    let outcome = supervise_lane(
        options,
        &spec_path,
        &scenario.id,
        &display,
        xvfb_pgid,
        ledger,
    )
    .await;
    xvfb.stop().await;
    ledger.remove(xvfb_pgid);
    let _ = std::fs::remove_dir_all(&lane);
    match outcome {
        Ok(record) => record,
        Err(reason) => failed(&scenario.id, reason),
    }
}

fn write_file(path: &Path, text: &str) -> Result<(), String> {
    std::fs::write(path, text).map_err(|error| format!("cannot write spec: {error}"))
}

fn failed(id: &str, reason: String) -> ScenarioResult {
    ScenarioResult {
        scenario: id.to_owned(),
        status: Status::Fail,
        step: None,
        reason: Some(reason),
        differences: Vec::new(),
    }
}
