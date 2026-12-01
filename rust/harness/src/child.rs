use std::env;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use opentranslate_core::error::CoreError;
use serde_json::Value;

use crate::lines::{
    FAKE_PORT_MESSAGE, FAKE_SERVER_MISSING_MESSAGE, field, library_failure, read_number,
};

const FAKE_SERVER_ENV: &str = "ORACLE_FAKE_SERVER";
const FAKE_PORT_TIMEOUT_ENV: &str = "ORACLE_FAKE_PORT_TIMEOUT_MS";
const NODE_PROGRAM_ENV: &str = "ORACLE_NODE";
const DEFAULT_NODE_PROGRAM: &str = "node";
const PROXY_ENVIRONMENT_NAMES: [&str; 8] = [
    "HTTP_PROXY",
    "HTTPS_PROXY",
    "ALL_PROXY",
    "NO_PROXY",
    "http_proxy",
    "https_proxy",
    "all_proxy",
    "no_proxy",
];
const DEFAULT_FAKE_PORT_TIMEOUT: Duration = Duration::from_secs(10);
const FAKE_SCRIPT_PATH: &str = "tests/parity/fake-provider/server.ts";
const GRACE: Duration = Duration::from_secs(2);
const POLL: Duration = Duration::from_millis(5);

pub(crate) fn spawn_fake() -> Result<(Child, ChildStdin, u16), CoreError> {
    let script = fake_server_script(env::var(FAKE_SERVER_ENV).ok().as_deref())?;
    let mut command = Command::new(node_program());
    for name in PROXY_ENVIRONMENT_NAMES {
        command.env_remove(name);
    }
    let mut child = command
        .arg(&script)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| library_failure("Error", FAKE_PORT_MESSAGE))?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| library_failure("Error", FAKE_PORT_MESSAGE))?;
    let stdin = child
        .stdin
        .take()
        .ok_or_else(|| library_failure("Error", FAKE_PORT_MESSAGE))?;
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || read_port_line(stdout, &sender));
    let port = match wait_for_port(&receiver) {
        Ok(port) => port,
        Err(error) => {
            terminate(&mut child, Some(stdin));
            return Err(error);
        }
    };
    Ok((child, stdin, port))
}

pub(crate) fn terminate(child: &mut Child, stdin: Option<ChildStdin>) {
    drop(stdin);
    let deadline = Instant::now() + GRACE;
    while Instant::now() < deadline {
        if matches!(child.try_wait(), Ok(Some(_))) {
            return;
        }
        thread::sleep(POLL);
    }
    let _ = child.kill();
    let _ = child.wait();
}

fn wait_for_port(receiver: &Receiver<Result<u16, CoreError>>) -> Result<u16, CoreError> {
    let timeout = port_timeout();
    let deadline = Instant::now() + timeout;
    loop {
        match receiver.try_recv() {
            Ok(result) => return result,
            Err(TryRecvError::Disconnected) => {
                return Err(library_failure("Error", FAKE_PORT_MESSAGE));
            }
            Err(TryRecvError::Empty) => {
                if Instant::now() >= deadline {
                    return Err(library_failure("Error", FAKE_PORT_MESSAGE));
                }
                thread::sleep(POLL);
            }
        }
    }
}

#[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
fn port_timeout() -> Duration {
    env::var(FAKE_PORT_TIMEOUT_ENV)
        .ok()
        .and_then(|raw| raw.parse::<f64>().ok())
        .filter(|value| value.is_finite() && *value > 0.0)
        .map_or(DEFAULT_FAKE_PORT_TIMEOUT, |value| {
            Duration::from_millis(value as u64)
        })
}

fn read_port_line(stdout: ChildStdout, sender: &Sender<Result<u16, CoreError>>) {
    let mut reader = BufReader::new(stdout);
    let mut line = String::new();
    let result = match reader.read_line(&mut line) {
        Ok(0) | Err(_) => Err(library_failure("Error", FAKE_PORT_MESSAGE)),
        Ok(_) => port_of_port_line(line.trim()),
    };
    let _ = sender.send(result);
    for _ in reader.lines() {}
}

#[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
fn port_of_port_line(line: &str) -> Result<u16, CoreError> {
    let failure = || library_failure("Error", &format!("{FAKE_PORT_MESSAGE}: {line}"));
    let parsed: Value = serde_json::from_str(line).map_err(|_| failure())?;
    read_number(field(&parsed, "port"))
        .filter(|port| port.fract() == 0.0 && (1.0..=65_535.0).contains(port))
        .map(|port| port as u16)
        .ok_or_else(failure)
}

fn fake_server_script(from_env: Option<&str>) -> Result<PathBuf, CoreError> {
    if let Some(configured) = from_env.filter(|value| !value.is_empty()) {
        let path = absolute(configured);
        if path.exists() {
            return Ok(path);
        }
        return Err(library_failure(
            "Error",
            &format!("{FAKE_SERVER_MISSING_MESSAGE}: {}", path.display()),
        ));
    }
    let candidates = script_candidates();
    candidates
        .iter()
        .find(|candidate| candidate.exists())
        .cloned()
        .ok_or_else(|| {
            library_failure(
                "Error",
                &format!(
                    "{FAKE_SERVER_MISSING_MESSAGE}: {}",
                    candidates
                        .iter()
                        .map(|candidate| candidate.display().to_string())
                        .collect::<Vec<String>>()
                        .join(", ")
                ),
            )
        })
}

fn script_candidates() -> Vec<PathBuf> {
    vec![
        absolute(FAKE_SCRIPT_PATH),
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join(FAKE_SCRIPT_PATH),
    ]
}

fn absolute(path: &str) -> PathBuf {
    let candidate = PathBuf::from(path);
    if candidate.is_absolute() {
        return candidate;
    }
    match env::current_dir() {
        Ok(root) => root.join(candidate),
        Err(_) => candidate,
    }
}

fn node_program() -> String {
    env::var(NODE_PROGRAM_ENV)
        .ok()
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| DEFAULT_NODE_PROGRAM.to_owned())
}
