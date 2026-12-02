use std::path::Path;
use std::process::Stdio;

use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;

use crate::events::{group_event_pgid, handle_event_line};
use crate::procctl;
use crate::results::ScenarioResult;
use crate::run::RunOptions;
use crate::teardown::GroupLedger;
use crate::timeouts;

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

pub(crate) async fn supervise_lane(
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
