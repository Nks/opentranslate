use std::process::Stdio;

use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;

use crate::exec::Session;
use crate::timeouts;

const SAMPLE_LINES: usize = 60;

impl Session {
    pub async fn step_timeout_evidence(&self) -> String {
        let process = match self.app.as_ref().and_then(crate::appctl::App::pid) {
            Some(pid) => match read_proc_state(pid) {
                Some(summary) => format!("app pid {pid} {summary}"),
                None => format!("app pid {pid}: /proc status unreadable"),
            },
            None => "app: no running process".to_owned(),
        };
        let traffic = if std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_some() {
            sample_session_bus().await
        } else {
            "dbus traffic: no session bus address in the environment".to_owned()
        };
        let stderr = self
            .app
            .as_ref()
            .map_or_else(String::new, crate::appctl::App::stderr_tail);
        let stderr_note = if stderr.is_empty() {
            "app stderr: empty".to_owned()
        } else {
            let tail: Vec<&str> = stderr.lines().rev().take(8).collect();
            format!("app stderr tail: {}", tail.join(" / "))
        };
        format!("timeout evidence: {process}; {traffic}; {stderr_note}")
    }
}

fn read_proc_state(pid: u32) -> Option<String> {
    let text = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    proc_state_summary(&text)
}

#[must_use]
pub fn proc_state_summary(status: &str) -> Option<String> {
    let mut state = None;
    let mut threads = None;
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("State:") {
            state = Some(rest.trim().to_owned());
        }
        if let Some(rest) = line.strip_prefix("Threads:") {
            threads = Some(rest.trim().to_owned());
        }
    }
    let state = state?;
    let threads = threads?;
    Some(format!("state={state} threads={threads}"))
}

async fn sample_session_bus() -> String {
    let child = Command::new("dbus-monitor")
        .arg("--profile")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn();
    let mut child = match child {
        Ok(child) => child,
        Err(error) => return format!("dbus traffic: dbus-monitor unavailable ({error})"),
    };
    let Some(stdout) = child.stdout.take() else {
        return "dbus traffic: dbus-monitor has no stdout pipe".to_owned();
    };
    let mut reader = BufReader::new(stdout).lines();
    let mut lines: Vec<String> = Vec::new();
    let deadline = tokio::time::Instant::now() + timeouts::DBUS_SAMPLE_WINDOW;
    while lines.len() < SAMPLE_LINES {
        let Ok(maybe_line) = tokio::time::timeout_at(deadline, reader.next_line()).await else {
            break;
        };
        match maybe_line {
            Ok(Some(line)) => lines.push(line),
            Ok(None) => break,
            Err(error) => {
                lines.push(format!("read failed: {error}"));
                break;
            }
        }
    }
    let _ = child.start_kill();
    let _ = child.wait().await;
    sample_text(&lines, SAMPLE_LINES)
}

#[must_use]
pub fn sample_text(lines: &[String], max_lines: usize) -> String {
    if lines.is_empty() {
        return "dbus traffic: none seen in the sample window".to_owned();
    }
    let kept: Vec<&str> = lines
        .iter()
        .take(max_lines.max(1))
        .map(String::as_str)
        .collect();
    format!("dbus traffic: {} line(s): {}", kept.len(), kept.join(" | "))
}

#[cfg(test)]
mod tests {
    use super::{SAMPLE_LINES, proc_state_summary, sample_text};

    const PROC_SAMPLE: &str = "Name:\topentranslat\nUmask:\t0022\nState:\tS (sleeping)\nTgid:\t4242\nThreads:\t9\nSigBlk:\t0000000000000000\n";

    #[test]
    fn empty_capture_says_no_traffic() {
        assert!(sample_text(&[], SAMPLE_LINES).contains("none seen"));
    }

    #[test]
    fn capture_is_joined_and_capped() {
        let lines: Vec<String> = (0..200).map(|index| format!("line{index}")).collect();
        let text = sample_text(&lines, 60);
        assert!(text.contains("60 line(s)"), "{text}");
        assert!(!text.contains("line60"), "{text}");
        assert!(text.contains("line59"), "{text}");
    }

    #[test]
    fn summary_reads_state_and_thread_count() {
        assert_eq!(
            proc_state_summary(PROC_SAMPLE).as_deref(),
            Some("state=S (sleeping) threads=9")
        );
    }

    #[test]
    fn summary_needs_both_fields() {
        assert_eq!(proc_state_summary("State:\tR (running)\n"), None);
        assert_eq!(proc_state_summary("Threads:\t3\n"), None);
    }
}
