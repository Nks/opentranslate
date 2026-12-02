use std::io::Write;
use std::path::Path;

use serde_json::{Value, json};

use crate::binding::Binding;
use crate::delegation;
use crate::exec::Session;
use crate::fake::FakeProvider;
use crate::results::{AppliedDifference, ScenarioResult, Status};
use crate::scenario::Scenario;
use crate::spec::{Spec, parse_spec};
use crate::steps::run_steps;
use crate::teardown::{self, SweepGuard};
use crate::timeouts;
use crate::tree::Tree;

type ExecOutcome = Result<Vec<AppliedDifference>, (ScenarioResult, String)>;

pub async fn supervise(
    spec_path: &str,
    watch_pid: Option<u32>,
    sweep_pgids: Vec<u32>,
) -> Result<(), String> {
    if !teardown::leads_own_group() {
        return delegation::delegate(spec_path, watch_pid, sweep_pgids).await;
    }
    supervise_as_group_leader(spec_path, watch_pid, sweep_pgids).await
}

async fn supervise_as_group_leader(
    spec_path: &str,
    watch_pid: Option<u32>,
    sweep_pgids: Vec<u32>,
) -> Result<(), String> {
    let _sweep = SweepGuard::armed();
    watch_driver_death(watch_pid, sweep_pgids);
    emit("group", &json!({ "pgid": std::process::id() }));
    let display = std::env::var("DISPLAY")
        .ok()
        .filter(|value| !value.is_empty())
        .ok_or_else(|| "supervise: DISPLAY not set; the runner must start Xvfb".to_owned())?;
    let text =
        std::fs::read_to_string(spec_path).map_err(|error| format!("spec read failed: {error}"))?;
    let spec = parse_spec(&text)?;
    let outcome = execute(spec, &display).await;
    match &outcome {
        Ok(differences) => emit(
            "result",
            &json!({
                "status": "pass",
                "differences": differences
                    .iter()
                    .map(AppliedDifference::to_value)
                    .collect::<Vec<Value>>(),
            }),
        ),
        Err((record, debug)) => {
            let mut value = record.to_value();
            if let Some(object) = value.as_object_mut() {
                object.insert("debug".to_owned(), Value::String(debug.clone()));
            }
            emit("result", &value);
        }
    }
    match outcome {
        Ok(_) => Ok(()),
        Err((record, _)) => Err(record.reason.unwrap_or_else(|| "failed".to_owned())),
    }
}

fn watch_driver_death(watch_pid: Option<u32>, sweep_pgids: Vec<u32>) {
    let target = watch_pid.or_else(teardown::self_ppid);
    let Some(target) = target else {
        return;
    };
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(timeouts::PARENT_POLL_INTERVAL).await;
            if !teardown::proc_alive(target) {
                eprintln!("supervisor: run process {target} gone; sweeping own process group");
                teardown::sweep_group_excluding_self(std::process::id());
                for pgid in sweep_pgids {
                    teardown::sweep_group_excluding_self(pgid);
                }
                std::process::exit(1);
            }
        }
    });
}

pub(crate) fn emit(kind: &str, value: &Value) {
    let line = format!("EVENT {kind} {value}\n");
    let written = std::io::stdout()
        .write_all(line.as_bytes())
        .and_then(|()| std::io::stdout().flush());
    if let Err(error) = written {
        eprintln!("supervisor: driver pipe closed ({error}); sweeping own process group");
        teardown::sweep_group_excluding_self(std::process::id());
        std::process::exit(1);
    }
}

async fn execute(spec: Spec, display: &str) -> ExecOutcome {
    let Spec {
        scenario,
        scenario_raw,
        binding,
        app_bin,
        node_binary,
        server_file,
        xdg_dir,
        fixture_source_dir,
        dump_steps,
    } = spec;
    emit(
        "start",
        &json!({ "scenario": scenario.id, "title": scenario.title, "raw": scenario_raw }),
    );
    let mut fake = FakeProvider::start(&node_binary, &server_file, &scenario.routes)
        .await
        .map_err(|error| (failure(&scenario.id, None, error), String::new()))?;
    let lane = Lane {
        app_bin: app_bin.as_path(),
        xdg_dir: xdg_dir.as_path(),
        fixture_source_dir: fixture_source_dir.as_deref(),
        display,
    };
    let outcome = run_scenario(&binding, &fake.origin, &scenario, &lane, dump_steps).await;
    let paths = fake.request_paths().await;
    emit(
        "debug",
        &json!({ "scenario": scenario.id, "step": Value::Null, "text": format!("fake requests: {}", paths.join(", ")) }),
    );
    fake.stop().await;
    outcome
}

struct Lane<'a> {
    app_bin: &'a Path,
    xdg_dir: &'a Path,
    fixture_source_dir: Option<&'a Path>,
    display: &'a str,
}

async fn run_scenario(
    binding: &Binding,
    fake_origin: &str,
    scenario: &Scenario,
    lane: &Lane<'_>,
    dump_steps: bool,
) -> ExecOutcome {
    let tree = Tree::connect()
        .await
        .map(|tree| (tree, ()))
        .map_err(|error| (failure(&scenario.id, None, error), String::new()))?
        .0;
    let mut session = Session::new(
        tree,
        binding.clone(),
        fake_origin.to_owned(),
        scenario.clone(),
        lane.app_bin.to_path_buf(),
        lane.xdg_dir.to_path_buf(),
        lane.display.to_owned(),
        lane.fixture_source_dir.map(Path::to_path_buf),
    );
    let mut applied: Vec<AppliedDifference> = Vec::new();
    let budget = tokio::time::timeout(
        timeouts::SCENARIO_TIMEOUT,
        run_steps(&mut session, scenario, dump_steps, &mut applied),
    );
    let outcome: Result<(), (Option<u64>, String)> = match budget.await {
        Ok(Ok(())) => {
            let death = session.app_death_note();
            if death.is_empty() {
                Ok(())
            } else {
                Err((
                    None,
                    format!(
                        "{}: app process died after the last step{death}",
                        scenario.id
                    ),
                ))
            }
        }
        Ok(Err(inner)) => Err(inner),
        Err(_) => Err((
            None,
            format!(
                "{} scenario: timed out after {}ms",
                scenario.id,
                timeouts::SCENARIO_TIMEOUT.as_millis()
            ),
        )),
    };
    let result = match outcome {
        Ok(()) => Ok(applied),
        Err((index, reason)) => {
            let debug = tokio::time::timeout(timeouts::DEBUG_DUMP_TIMEOUT, session.debug_dump())
                .await
                .unwrap_or_else(|_| "debug dump timed out".to_owned());
            emit(
                "debug",
                &json!({ "scenario": scenario.id, "step": index, "text": debug }),
            );
            let mut record = failure(&scenario.id, index, reason);
            record.differences = applied;
            Err((record, debug))
        }
    };
    session.teardown().await;
    result
}

fn failure(id: &str, step: Option<u64>, reason: String) -> ScenarioResult {
    ScenarioResult {
        scenario: id.to_owned(),
        status: Status::Fail,
        step,
        reason: Some(reason),
        differences: Vec::new(),
    }
}
