use std::path::{Path, PathBuf};
use std::process::Stdio;

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::signal::unix::{SignalKind, signal};

use crate::appctl::Xvfb;
use crate::events::{group_event_pgid, handle_event_line};
use crate::gating;
use crate::procctl;
use crate::results::{self, ScenarioResult, Status};
use crate::rundir::TempRunDir;
use crate::scenario::{Scenario, parse_scenarios};
use crate::teardown::GroupLedger;
use crate::timeouts;

pub struct RunOptions {
    pub group_file: PathBuf,
    pub include: Vec<String>,
    pub app_bin: PathBuf,
    pub node_binary: String,
    pub server_file: PathBuf,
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
    Ok(())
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
    if let Some(reason) = gating::skip_reason(scenario) {
        return ScenarioResult {
            scenario: scenario.id.clone(),
            status: Status::Skip,
            step: None,
            reason: Some(reason),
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
            "node": options.node_binary,
            "server": options.server_file.to_string_lossy(),
            "xdg": lane.join("xdg").to_string_lossy(),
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
    }
}

struct LaneGroups<'a> {
    groups: Vec<u32>,
    ledger: &'a GroupLedger,
}

impl LaneGroups<'_> {
    fn register(&mut self, pgid: u32) {
        if pgid > 0 && !self.groups.contains(&pgid) {
            self.groups.push(pgid);
            self.ledger.register(pgid);
        }
    }

    async fn sweep(&mut self, hard: bool) {
        for pgid in self.groups.clone() {
            if !hard && procctl::group_alive(pgid).await {
                if !procctl::wait_group_gone(pgid, timeouts::APP_KILL_GRACE).await {
                    procctl::terminate_group(pgid).await;
                }
            } else if hard {
                procctl::terminate_group(pgid).await;
            }
            self.ledger.remove(pgid);
        }
        self.groups.clear();
    }
}

async fn supervise_lane(
    options: &RunOptions,
    spec_path: &Path,
    scenario_id: &str,
    display: &str,
    xvfb_pgid: u32,
    ledger: &GroupLedger,
) -> Result<ScenarioResult, String> {
    let self_exe = std::env::current_exe().map_err(|error| error.to_string())?;
    let mut child = Command::new(&options.dbus_binary)
        .arg("--")
        .arg(self_exe)
        .arg("supervise")
        .arg("--spec")
        .arg(spec_path)
        .arg("--watch")
        .arg(std::process::id().to_string())
        .arg("--sweep")
        .arg(xvfb_pgid.to_string())
        .env("DISPLAY", display)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .process_group(0)
        .kill_on_drop(true)
        .spawn()
        .map_err(|error| format!("supervisor spawn failed: {error}"))?;
    let mut lane = LaneGroups {
        groups: Vec::new(),
        ledger,
    };
    lane.register(child.id().unwrap_or_default());
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "supervisor: no stdout pipe".to_owned())?;
    let mut reader = BufReader::new(stdout).lines();
    let budget = timeouts::SCENARIO_TIMEOUT + timeouts::SUPERVISOR_GRACE;
    let outcome = tokio::time::timeout(budget, async {
        let mut final_record: Option<ScenarioResult> = None;
        loop {
            let Some(event_line) = reader
                .next_line()
                .await
                .map_err(|error| format!("supervisor stdout: {error}"))?
            else {
                break;
            };
            if let Some(pgid) = group_event_pgid(&event_line) {
                lane.register(pgid);
                continue;
            }
            handle_event_line(&event_line, scenario_id, &mut final_record);
            if final_record.is_some() {
                break;
            }
        }
        lane.sweep(false).await;
        let status = child
            .wait()
            .await
            .map_err(|error| format!("supervisor wait: {error}"))?;
        match final_record {
            Some(record) => Ok(record),
            None => Err(format!(
                "supervisor exited ({status}) without a result line"
            )),
        }
    })
    .await;
    if let Ok(inner) = outcome {
        return inner;
    }
    lane.sweep(true).await;
    let _ = child.wait().await;
    Err("supervisor exceeded the scenario budget and was killed".to_owned())
}
