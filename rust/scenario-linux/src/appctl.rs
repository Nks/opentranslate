use std::path::Path;
use std::process::Stdio;
use std::sync::{Arc, Mutex};

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStderr, ChildStdin, Command};

use crate::procctl;
use crate::timeouts;

pub struct Xvfb {
    child: Child,
    pub display: String,
}

impl Xvfb {
    pub async fn start(binary: &str, tag: &str) -> Result<Self, String> {
        let mut child = Command::new(binary)
            .args([
                "-displayfd",
                "1",
                "-screen",
                "0",
                "1280x960x24",
                "-nolisten",
                "tcp",
            ])
            .env("OPENTRANSLATE_SCENARIO_TAG", tag)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .process_group(0)
            .kill_on_drop(true)
            .spawn()
            .map_err(|error| format!("xvfb spawn failed: {error}"))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "xvfb: no stdout pipe".to_owned())?;
        let mut reader = BufReader::new(stdout).lines();
        let display_line = tokio::time::timeout(timeouts::XVFB_START_TIMEOUT, reader.next_line())
            .await
            .map_err(|_| "xvfb: no display line within timeout".to_owned())?
            .map_err(|error| format!("xvfb: display line read failed: {error}"))?
            .ok_or_else(|| "xvfb: stdout closed before display line".to_owned())?;
        let display = display_line.trim().to_owned();
        if display.is_empty() {
            procctl::terminate(&mut child, timeouts::XVFB_STOP_TIMEOUT).await;
            return Err("xvfb: empty display line".to_owned());
        }
        Ok(Self { child, display })
    }

    #[must_use]
    pub fn pgid(&self) -> u32 {
        self.child.id().unwrap_or_default()
    }

    pub async fn stop(&mut self) {
        procctl::terminate(&mut self.child, timeouts::XVFB_STOP_TIMEOUT).await;
    }
}

pub struct App {
    child: Child,
    stdin: Option<ChildStdin>,
    pub stderr_tail: Arc<Mutex<Vec<String>>>,
}

impl App {
    pub fn spawn(binary: &Path, data_dir: &Path, display: &str) -> Result<Self, String> {
        let mut command = Command::new(binary);
        command
            .env("XDG_CONFIG_HOME", data_dir)
            .env("GDK_BACKEND", "x11")
            .env("GTK_A11Y", "atspi")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        if !display.is_empty() {
            command.env("DISPLAY", display);
        }
        let mut child = command
            .spawn()
            .map_err(|error| format!("app spawn failed: {error}"))?;
        let stdin = child.stdin.take();
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| "app: no stderr pipe".to_owned())?;
        let tail = Arc::new(Mutex::new(Vec::new()));
        collect_tail(stderr, Arc::clone(&tail));
        Ok(Self {
            child,
            stdin,
            stderr_tail: tail,
        })
    }

    #[must_use]
    pub fn pid(&self) -> Option<u32> {
        self.child.id()
    }

    pub fn poll_exit(&mut self) -> Option<Result<std::process::ExitStatus, std::io::Error>> {
        match self.child.try_wait() {
            Ok(Some(status)) => Some(Ok(status)),
            Ok(None) => None,
            Err(error) => Some(Err(error)),
        }
    }

    pub async fn close(&mut self) {
        if let Some(mut stdin) = self.stdin.take() {
            let _ = stdin.shutdown().await;
        }
        procctl::terminate(&mut self.child, timeouts::APP_STOP_TIMEOUT).await;
    }

    pub fn stderr_tail(&self) -> String {
        let Ok(lines) = self.stderr_tail.lock() else {
            return "stderr tail unavailable".to_owned();
        };
        lines.join("\n")
    }
}

fn collect_tail(stderr: ChildStderr, tail: Arc<Mutex<Vec<String>>>) {
    tokio::spawn(async move {
        let mut reader = BufReader::new(stderr).lines();
        while let Ok(Some(line)) = reader.next_line().await {
            let Ok(mut lines) = tail.lock() else {
                return;
            };
            lines.push(line);
            let overflow = lines.len().saturating_sub(timeouts::APP_STDERR_TAIL_LINES);
            if overflow > 0 {
                lines.drain(0..overflow);
            }
        }
    });
}
