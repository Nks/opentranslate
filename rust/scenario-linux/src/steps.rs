use serde_json::json;

use crate::exec::Session;
use crate::scenario::{Scenario, Step};
use crate::supervise::emit;
use crate::timeouts;

pub(crate) async fn run_steps(
    session: &mut Session,
    scenario: &Scenario,
    dump_steps: bool,
) -> Result<(), (Option<u64>, String)> {
    for (index, step) in scenario.steps.iter().enumerate() {
        let step_index = u64::try_from(index).unwrap_or(u64::MAX);
        let death = session.app_death_note();
        if !death.is_empty() {
            return Err((
                Some(step_index),
                format!("{} step {step_index}: {death}", scenario.id),
            ));
        }
        execute_step(session, step, &scenario.id, step_index)
            .await
            .map_err(|reason| (Some(step_index), reason))?;
        emit_step_ok(session, scenario, step_index, dump_steps).await;
    }
    Ok(())
}

async fn execute_step(
    session: &mut Session,
    step: &Step,
    scenario_id: &str,
    step_index: u64,
) -> Result<(), String> {
    let outcome =
        tokio::time::timeout(timeouts::STEP_DEADLINE, session.run_step(step.clone())).await;
    match outcome {
        Ok(Ok(())) => Ok(()),
        Ok(Err(reason)) => {
            let death = session.app_death_note();
            let evidence = if reason.contains("timed out") {
                timeout_evidence(session).await
            } else {
                String::new()
            };
            Err(format!(
                "{scenario_id} step {step_index} failed: {reason}{death}{evidence}"
            ))
        }
        Err(_) => Err(format!(
            "{scenario_id} step {step_index}: timed out after {}ms; {}",
            timeouts::STEP_DEADLINE.as_millis(),
            timeout_evidence(session).await
        )),
    }
}

async fn timeout_evidence(session: &Session) -> String {
    match tokio::time::timeout(
        timeouts::DEBUG_DUMP_TIMEOUT,
        session.step_timeout_evidence(),
    )
    .await
    {
        Ok(note) => format!("; {note}"),
        Err(_) => "; timeout evidence: capture timed out".to_owned(),
    }
}

async fn emit_step_ok(session: &Session, scenario: &Scenario, step_index: u64, dump_steps: bool) {
    emit(
        "step",
        &json!({ "scenario": scenario.id, "step": step_index, "status": "ok" }),
    );
    if dump_steps {
        emit(
            "debug",
            &json!({ "scenario": scenario.id, "step": step_index, "text": session.debug_dump().await }),
        );
    }
}
