use std::io::Write;
use std::path::Path;

use serde_json::{Value, json};

use crate::binding::Binding;
use crate::delegation;
use crate::exec::Session;
use crate::fake::FakeProvider;
use crate::results::{ScenarioResult, Status};
use crate::scenario::Scenario;
use crate::spec::{Spec, parse_spec};
use crate::teardown::{self, SweepGuard};
use crate::timeouts;
use crate::tree::Tree;

type ExecOutcome = Result<(), (ScenarioResult, String)>;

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
        Ok(()) => emit("result", &json!({ "status": "pass" })),
        Err((record, debug)) => {
            let mut value = record.to_value();
            if let Some(object) = value.as_object_mut() {
                object.insert("debug".to_owned(), Value::String(debug.clone()));
            }
            emit("result", &value);
        }
    }
    match outcome {
        Ok(()) => Ok(()),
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

fn emit(kind: &str, value: &Value) {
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
        dump_steps,
    } = spec;
    emit(
        "start",
        &json!({ "scenario": scenario.id, "title": scenario.title, "raw": scenario_raw }),
    );
    let mut fake = FakeProvider::start(&node_binary, &server_file, &scenario.routes)
        .await
        .map_err(|error| (failure(&scenario.id, None, error), String::new()))?;
    let outcome = run_scenario(
        &binding,
        &fake.origin,
        &scenario,
        &app_bin,
        &xdg_dir,
        display,
        dump_steps,
    )
    .await;
    let paths = fake.request_paths().await;
    emit(
        "debug",
        &json!({ "scenario": scenario.id, "step": Value::Null, "text": format!("fake requests: {}", paths.join(", ")) }),
    );
    fake.stop().await;
    outcome
}

async fn run_scenario(
    binding: &Binding,
    fake_origin: &str,
    scenario: &Scenario,
    app_bin: &Path,
    xdg_dir: &Path,
    display: &str,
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
        app_bin.to_path_buf(),
        xdg_dir.to_path_buf(),
        display.to_owned(),
    );
    let budget = tokio::time::timeout(
        timeouts::SCENARIO_TIMEOUT,
        run_steps(&mut session, scenario, dump_steps),
    );
    let outcome = match budget.await {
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
        Ok(()) => Ok(()),
        Err((index, reason)) => {
            let debug = tokio::time::timeout(timeouts::DEBUG_DUMP_TIMEOUT, session.debug_dump())
                .await
                .unwrap_or_else(|_| "debug dump timed out".to_owned());
            emit(
                "debug",
                &json!({ "scenario": scenario.id, "step": index, "text": debug }),
            );
            Err((failure(&scenario.id, index, reason), debug))
        }
    };
    session.teardown().await;
    result
}

async fn run_steps(
    session: &mut Session,
    scenario: &Scenario,
    dump_steps: bool,
) -> Result<(), (Option<u64>, String)> {
    for (index, step) in scenario.steps.iter().enumerate() {
        let death = session.app_death_note();
        if !death.is_empty() {
            return Err((
                Some(index as u64),
                format!("{} step {index}: {death}", scenario.id),
            ));
        }
        let outcome =
            tokio::time::timeout(timeouts::STEP_DEADLINE, session.run_step(step.clone())).await;
        match outcome {
            Ok(Ok(())) => {
                emit(
                    "step",
                    &json!({ "scenario": scenario.id, "step": index, "status": "ok" }),
                );
                if dump_steps {
                    emit(
                        "debug",
                        &json!({ "scenario": scenario.id, "step": index, "text": session.debug_dump().await }),
                    );
                }
            }
            Ok(Err(reason)) => {
                let death = session.app_death_note();
                return Err((
                    Some(index as u64),
                    format!("{} step {index} failed: {reason}{death}", scenario.id),
                ));
            }
            Err(_) => {
                return Err((
                    Some(index as u64),
                    format!(
                        "{} step {index}: timed out after {}ms",
                        scenario.id,
                        timeouts::STEP_DEADLINE.as_millis()
                    ),
                ));
            }
        }
    }
    Ok(())
}

fn failure(id: &str, step: Option<u64>, reason: String) -> ScenarioResult {
    ScenarioResult {
        scenario: id.to_owned(),
        status: Status::Fail,
        step,
        reason: Some(reason),
    }
}
