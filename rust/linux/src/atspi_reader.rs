use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use zbus::Connection;
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

const MAX_NODES: usize = 6000;
const ROOT_PATH: &str = "/org/a11y/atspi/accessible/root";
const HARD_SLACK: Duration = Duration::from_secs(5);

pub(crate) enum NamesOutcome {
    Nodes(Vec<(String, String)>),
    Failed(String),
}

pub(crate) struct NamesProbe {
    receiver: Receiver<NamesOutcome>,
    worker: Option<JoinHandle<()>>,
    stop: Arc<AtomicBool>,
}

impl NamesProbe {
    pub(crate) fn start(app_name: String, window_title: String, timeout: Duration) -> Self {
        let (sender, receiver) = channel::<NamesOutcome>();
        let stop = Arc::new(AtomicBool::new(false));
        let stop_worker = Arc::clone(&stop);
        let worker = std::thread::spawn(move || {
            let built = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build();
            let Ok(runtime) = built else {
                let _ignored =
                    sender.send(NamesOutcome::Failed("probe runtime unavailable".to_owned()));
                return;
            };
            let outcome = runtime.block_on(async {
                let bounded = tokio::time::timeout(
                    timeout + HARD_SLACK,
                    collect_names(app_name, window_title, timeout, stop_worker),
                )
                .await;
                match bounded {
                    Ok(inner) => inner,
                    Err(_) => Err("probe exceeded its hard bound".to_owned()),
                }
            });
            let sent = match outcome {
                Ok(nodes) => NamesOutcome::Nodes(nodes),
                Err(reason) => NamesOutcome::Failed(reason),
            };
            let _ignored = sender.send(sent);
        });
        Self {
            receiver,
            worker: Some(worker),
            stop,
        }
    }

    pub(crate) fn poll(&self) -> Option<NamesOutcome> {
        match self.receiver.try_recv() {
            Ok(outcome) => Some(outcome),
            Err(TryRecvError::Disconnected) => {
                Some(NamesOutcome::Failed("probe thread died".to_owned()))
            }
            Err(TryRecvError::Empty) => None,
        }
    }

    pub(crate) fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(worker) = self.worker.take() {
            let deadline = Instant::now() + Duration::from_secs(2);
            while Instant::now() < deadline && !worker.is_finished() {
                std::thread::sleep(Duration::from_millis(20));
            }
            let _ignored = worker.join();
        }
    }
}

async fn collect_names(
    app_name: String,
    window_title: String,
    timeout: Duration,
    stop: Arc<AtomicBool>,
) -> Result<Vec<(String, String)>, String> {
    let deadline = Instant::now() + timeout;
    let a11y = connect_a11y_bus().await?;
    let mut last_error = String::from("application node never appeared");
    while Instant::now() < deadline {
        if stop.load(Ordering::Relaxed) {
            return Err("probe stopped by the smoke".to_owned());
        }
        match walk_app(&a11y, &app_name).await {
            Ok(nodes) => {
                let frame_shown = nodes
                    .iter()
                    .any(|(role, name)| role == "frame" && *name == window_title);
                if frame_shown {
                    return Ok(nodes);
                }
                let frames: Vec<String> = nodes
                    .iter()
                    .filter(|(role, _)| role == "frame")
                    .map(|(_, name)| name.clone())
                    .collect();
                let buttons: usize = nodes
                    .iter()
                    .filter(|(role, _)| role == "push button")
                    .count();
                last_error = format!(
                    "window {window_title:?} missing; frames {frames:?} buttons {buttons} nodes {}",
                    nodes.len()
                );
            }
            Err(reason) => last_error = reason,
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    Err(last_error)
}

async fn connect_a11y_bus() -> Result<Connection, String> {
    let session = zbus::connection::Builder::session()
        .map_err(|error| format!("session bus: {error}"))?
        .build()
        .await
        .map_err(|error| format!("session connect: {error}"))?;
    let response = session
        .call_method(
            Some("org.a11y.Bus"),
            "/org/a11y/bus",
            Some("org.a11y.Bus"),
            "GetAddress",
            &(),
        )
        .await
        .map_err(|error| format!("a11y address: {error}"))?;
    let (address,): (String,) = response
        .body()
        .deserialize()
        .map_err(|error| format!("a11y address body: {error}"))?;
    zbus::connection::Builder::address(address.as_str())
        .map_err(|error| format!("a11y address parse: {error}"))?
        .build()
        .await
        .map_err(|error| format!("a11y connect: {error}"))
}

async fn walk_app(a11y: &Connection, app_name: &str) -> Result<Vec<(String, String)>, String> {
    let root = root_path()?;
    let apps = children(a11y, "org.a11y.atspi.Registry", &root).await?;
    let mut collected = Vec::new();
    for (dest, path) in apps {
        let name = string_property(a11y, &dest, &path, "Name").await?;
        if name != app_name {
            continue;
        }
        let mut stack = vec![(dest, path)];
        while let Some((node_dest, node_path)) = stack.pop() {
            if collected.len() >= MAX_NODES {
                return Ok(collected);
            }
            let role = role_name(a11y, &node_dest, &node_path).await?;
            let label = string_property(a11y, &node_dest, &node_path, "Name").await?;
            collected.push((role, label));
            let kids = children(a11y, &node_dest, &node_path).await?;
            stack.extend(kids);
        }
        return Ok(collected);
    }
    Err(format!("app {app_name} not on the a11y bus"))
}

fn root_path() -> Result<OwnedObjectPath, String> {
    OwnedObjectPath::try_from(ROOT_PATH).map_err(|error| format!("root path: {error}"))
}

async fn children(
    a11y: &Connection,
    dest: &str,
    path: &OwnedObjectPath,
) -> Result<Vec<(String, OwnedObjectPath)>, String> {
    let response = a11y
        .call_method(
            Some(dest),
            path.as_ref(),
            Some("org.a11y.atspi.Accessible"),
            "GetChildren",
            &(),
        )
        .await
        .map_err(|error| format!("children: {error}"))?;
    let (entries,): (Vec<(String, OwnedObjectPath)>,) = response
        .body()
        .deserialize()
        .map_err(|error| format!("children body: {error}"))?;
    Ok(entries)
}

async fn role_name(
    a11y: &Connection,
    dest: &str,
    path: &OwnedObjectPath,
) -> Result<String, String> {
    let response = a11y
        .call_method(
            Some(dest),
            path.as_ref(),
            Some("org.a11y.atspi.Accessible"),
            "GetRole",
            &(),
        )
        .await
        .map_err(|error| format!("role: {error}"))?;
    let (role,): (u32,) = response
        .body()
        .deserialize()
        .map_err(|error| format!("role body: {error}"))?;
    Ok(role_label(role))
}

fn role_label(role: u32) -> String {
    match role {
        11 => "combo box".to_owned(),
        16 => "dialog".to_owned(),
        23 => "frame".to_owned(),
        29 => "label".to_owned(),
        43 => "push button".to_owned(),
        other => format!("role-{other}"),
    }
}

async fn string_property(
    a11y: &Connection,
    dest: &str,
    path: &OwnedObjectPath,
    property: &str,
) -> Result<String, String> {
    let response = a11y
        .call_method(
            Some(dest),
            path.as_ref(),
            Some("org.freedesktop.DBus.Properties"),
            "Get",
            &("org.a11y.atspi.Accessible", property),
        )
        .await
        .map_err(|error| format!("property {property}: {error}"))?;
    let (value,): (OwnedValue,) = response
        .body()
        .deserialize()
        .map_err(|error| format!("property body {property}: {error}"))?;
    Ok(value_to_string(value))
}

fn value_to_string(value: OwnedValue) -> String {
    match Value::from(value) {
        Value::Str(text) => text.into(),
        _ => String::new(),
    }
}
