use tokio::process::Command;

use crate::teardown;
use crate::timeouts;

pub async fn delegate(
    spec_path: &str,
    watch_pid: Option<u32>,
    sweep_pgids: Vec<u32>,
) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|error| format!("supervisor exe: {error}"))?;
    let mut command = Command::new(exe);
    command
        .arg("supervise")
        .arg("--spec")
        .arg(spec_path)
        .process_group(0)
        .kill_on_drop(true);
    if let Some(pid) = watch_pid {
        command.arg("--watch").arg(pid.to_string());
    }
    for pgid in &sweep_pgids {
        command.arg("--sweep").arg(pgid.to_string());
    }
    let mut inner = command
        .spawn()
        .map_err(|error| format!("supervisor delegation spawn failed: {error}"))?;
    let inner_pgid = inner.id().unwrap_or_default();
    let own_pgid = teardown::self_pgid().unwrap_or_default();
    let target = watch_pid.or_else(teardown::self_ppid);
    loop {
        tokio::select! {
            status = inner.wait() => {
                return match status {
                    Ok(status) if status.success() => Ok(()),
                    Ok(status) => Err(format!("supervisor group exited with {status}")),
                    Err(error) => Err(format!("supervisor group wait failed: {error}")),
                };
            }
            () = tokio::time::sleep(timeouts::PARENT_POLL_INTERVAL) => {
                if let Some(dead_target) = target
                    && !teardown::proc_alive(dead_target)
                {
                    eprintln!("supervisor: run process {dead_target} gone; sweeping supervisor groups");
                    teardown::sweep_group_excluding_self(inner_pgid);
                    if watch_pid.is_some() {
                        teardown::sweep_group_excluding_self(own_pgid);
                    }
                    for pgid in &sweep_pgids {
                        teardown::sweep_group_excluding_self(*pgid);
                    }
                    std::process::exit(1);
                }
            }
        }
    }
}
