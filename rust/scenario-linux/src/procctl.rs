use std::process::Stdio;
use std::time::Duration;

use tokio::process::{Child, Command};

use crate::timeouts;

const KILL_BINARY: &str = "/bin/kill";
const PKILL_BINARY: &str = "pkill";

pub async fn terminate(child: &mut Child, stop_budget: Duration) {
    let budget = stop_budget
        .min(timeouts::APP_TERM_GRACE + timeouts::APP_KILL_GRACE)
        .max(Duration::from_millis(100));
    let term_grace = budget / 3;
    let kill_grace = budget.saturating_sub(term_grace);
    if exited(child) {
        return;
    }
    let pid = child.id().unwrap_or_default();
    if pid > 0 && signal_pid(pid, "TERM").await && wait_within(child, term_grace).await {
        return;
    }
    if child.start_kill().is_err() {
        let _ = signal_pid(pid, "KILL").await;
    }
    if wait_within(child, kill_grace).await {
        return;
    }
    eprintln!("procctl: child {pid} survived TERM and KILL");
}

fn exited(child: &mut Child) -> bool {
    match child.try_wait() {
        Ok(None) => false,
        Ok(Some(_)) | Err(_) => true,
    }
}

async fn signal_pid(pid: u32, name: &str) -> bool {
    let attempt = Command::new(KILL_BINARY)
        .args([format!("-{name}"), pid.to_string()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .output()
        .await;
    matches!(attempt, Ok(status) if status.status.success())
}

pub async fn signal_group(pgid: u32, name: &str) -> bool {
    let attempt = Command::new(PKILL_BINARY)
        .args([format!("-{name}").as_str(), "-g", &pgid.to_string()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .output()
        .await;
    matches!(attempt, Ok(status) if status.status.success())
}

pub async fn group_alive(pgid: u32) -> bool {
    let attempt = Command::new("pgrep")
        .args(["-g", &pgid.to_string()])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .await;
    let Ok(status) = attempt else {
        return false;
    };
    if !status.status.success() {
        return false;
    }
    String::from_utf8_lossy(&status.stdout)
        .lines()
        .filter_map(|line| line.trim().parse::<u32>().ok())
        .any(process_is_live)
}

pub(crate) fn process_is_live(pid: u32) -> bool {
    let Ok(stat) = std::fs::read_to_string(format!("/proc/{pid}/stat")) else {
        return false;
    };
    let Some(tail) = stat.rfind(')').map(|index| &stat[index + 1..]) else {
        return false;
    };
    matches!(tail.split_whitespace().next(), Some(state) if state != "Z")
}

pub async fn terminate_group(pgid: u32) {
    if !group_alive(pgid).await {
        return;
    }
    let _ = signal_group(pgid, "TERM").await;
    if wait_group_gone(pgid, timeouts::APP_TERM_GRACE).await {
        return;
    }
    let _ = signal_group(pgid, "KILL").await;
    if wait_group_gone(pgid, timeouts::APP_KILL_GRACE).await {
        return;
    }
    eprintln!("procctl: process group {pgid} survived TERM and KILL");
}

pub async fn wait_group_gone(pgid: u32, grace: Duration) -> bool {
    let deadline = tokio::time::Instant::now() + grace;
    while tokio::time::Instant::now() < deadline {
        if !group_alive(pgid).await {
            return true;
        }
        tokio::time::sleep(timeouts::POLL_INTERVAL).await;
    }
    !group_alive(pgid).await
}

async fn wait_within(child: &mut Child, grace: Duration) -> bool {
    tokio::time::timeout(grace, child.wait())
        .await
        .is_ok_and(|result| result.is_ok())
}
