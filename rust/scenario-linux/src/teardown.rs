use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use crate::procctl;
use crate::timeouts;

fn self_stat_field(index: usize) -> Option<u32> {
    let stat = std::fs::read_to_string("/proc/self/stat").ok()?;
    let tail = &stat[stat.rfind(')')? + 1..];
    tail.split_whitespace()
        .nth(index)
        .and_then(|field| field.parse::<u32>().ok())
}

#[must_use]
pub fn self_pgid() -> Option<u32> {
    self_stat_field(2)
}

#[must_use]
pub fn self_ppid() -> Option<u32> {
    self_stat_field(1)
}

#[must_use]
pub fn leads_own_group() -> bool {
    self_pgid().is_some_and(|pgid| pgid == std::process::id())
}

#[must_use]
pub fn proc_alive(pid: u32) -> bool {
    pid > 0 && procctl::process_is_live(pid)
}

pub(crate) fn signal_pid_sync(pid: u32, name: &str) {
    let _ = std::process::Command::new("/bin/kill")
        .args([format!("-{name}").as_str(), &pid.to_string()])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
}

fn other_members(pgid: u32) -> Vec<u32> {
    let me = std::process::id();
    let Ok(output) = std::process::Command::new("pgrep")
        .args(["-g", &pgid.to_string()])
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
    else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| line.trim().parse::<u32>().ok())
        .filter(|pid| *pid != me && procctl::process_is_live(*pid))
        .collect()
}

fn wait_group_gone_sync(pgid: u32, grace: Duration) -> bool {
    let deadline = std::time::Instant::now() + grace;
    while std::time::Instant::now() < deadline {
        if other_members(pgid).is_empty() {
            return true;
        }
        std::thread::sleep(timeouts::POLL_INTERVAL);
    }
    other_members(pgid).is_empty()
}

pub fn sweep_group_excluding_self(pgid: u32) {
    let members = other_members(pgid);
    if members.is_empty() {
        return;
    }
    for pid in members {
        signal_pid_sync(pid, "TERM");
    }
    if wait_group_gone_sync(pgid, timeouts::APP_TERM_GRACE) {
        return;
    }
    for pid in other_members(pgid) {
        signal_pid_sync(pid, "KILL");
    }
    if wait_group_gone_sync(pgid, timeouts::APP_KILL_GRACE) {
        return;
    }
    eprintln!("teardown: process group {pgid} survived TERM and KILL");
}

pub struct SweepGuard {
    armed: bool,
}

impl SweepGuard {
    #[must_use]
    pub fn armed() -> Self {
        Self { armed: true }
    }
}

impl Drop for SweepGuard {
    fn drop(&mut self) {
        if self.armed {
            sweep_group_excluding_self(std::process::id());
        }
    }
}

#[derive(Clone, Default)]
pub struct GroupLedger {
    groups: Arc<Mutex<Vec<u32>>>,
}

impl GroupLedger {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&self, pgid: u32) {
        if pgid == 0 {
            return;
        }
        let mut guard = self.groups.lock().unwrap_or_else(PoisonError::into_inner);
        if !guard.contains(&pgid) {
            guard.push(pgid);
        }
    }

    pub fn remove(&self, pgid: u32) {
        let mut guard = self.groups.lock().unwrap_or_else(PoisonError::into_inner);
        guard.retain(|entry| *entry != pgid);
    }

    #[must_use]
    pub fn pending(&self) -> Vec<u32> {
        let guard = self.groups.lock().unwrap_or_else(PoisonError::into_inner);
        guard.clone()
    }
}

impl Drop for GroupLedger {
    fn drop(&mut self) {
        for pgid in self.pending() {
            sweep_group_excluding_self(pgid);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{GroupLedger, self_pgid, self_ppid};

    #[test]
    fn proc_identity_fields_are_readable() {
        assert!(self_pgid().is_some_and(|pgid| pgid > 0));
        assert!(self_ppid().is_some_and(|ppid| ppid > 0));
    }

    #[test]
    fn ledger_tracks_groups_idempotently() {
        let ledger = GroupLedger::new();
        ledger.register(4001);
        ledger.register(4001);
        ledger.register(4002);
        assert_eq!(ledger.pending(), vec![4001, 4002]);
        ledger.remove(4001);
        assert_eq!(ledger.pending(), vec![4002]);
        ledger.remove(4002);
        assert_eq!(ledger.pending(), Vec::<u32>::new());
    }

    #[test]
    fn ledger_ignores_zero_pgid() {
        let ledger = GroupLedger::new();
        ledger.register(0);
        assert_eq!(ledger.pending(), Vec::<u32>::new());
    }
}
