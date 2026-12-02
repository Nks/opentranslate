use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use zbus::Connection;
use zbus::zvariant::OwnedObjectPath;

use crate::atspi_reader::{
    children, connect_a11y_bus, role_name, root_path, states_of, string_property, text_content,
};
use crate::smoke_support::{SmokeLog, settle};

const MAX_NODES: usize = 6000;
const HARD_SLACK: Duration = Duration::from_secs(5);
const STATE_WORDS: usize = 2;
const SHOWING_BIT: u32 = 1 << 25;
const VISIBLE_BIT: u32 = 1 << 30;
const WALK_BATCH: usize = 32;

type Walked = (Option<VisibleNode>, Vec<(String, OwnedObjectPath)>);

pub(crate) struct VisibleNode {
    pub(crate) role: String,
    pub(crate) name: String,
    pub(crate) text: String,
    pub(crate) states: Vec<u32>,
}

#[must_use]
pub(crate) fn states_showing_and_visible(states: &[u32]) -> bool {
    states.len() == STATE_WORDS && states[0] & SHOWING_BIT != 0 && states[0] & VISIBLE_BIT != 0
}

pub(crate) enum WalkOutcome {
    Nodes(Vec<VisibleNode>),
    Failed(String),
}

pub(crate) struct VisibleNodesProbe {
    receiver: Receiver<WalkOutcome>,
    worker: Option<JoinHandle<()>>,
    stop: Arc<AtomicBool>,
}

impl VisibleNodesProbe {
    pub(crate) fn start(app_name: String, window_title: String, timeout: Duration) -> Self {
        let (sender, receiver) = channel::<WalkOutcome>();
        let stop = Arc::new(AtomicBool::new(false));
        let stop_worker = Arc::clone(&stop);
        let worker = std::thread::spawn(move || {
            let built = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build();
            let Ok(runtime) = built else {
                let _ignored =
                    sender.send(WalkOutcome::Failed("probe runtime unavailable".to_owned()));
                return;
            };
            let outcome = runtime.block_on(async {
                let bounded = tokio::time::timeout(
                    timeout + HARD_SLACK,
                    collect_visible(app_name, window_title, timeout, stop_worker),
                )
                .await;
                match bounded {
                    Ok(inner) => inner,
                    Err(_) => Err("probe exceeded its hard bound".to_owned()),
                }
            });
            let sent = match outcome {
                Ok(nodes) => WalkOutcome::Nodes(nodes),
                Err(reason) => WalkOutcome::Failed(reason),
            };
            let _ignored = sender.send(sent);
        });
        Self {
            receiver,
            worker: Some(worker),
            stop,
        }
    }

    pub(crate) fn poll(&self) -> Option<WalkOutcome> {
        match self.receiver.try_recv() {
            Ok(outcome) => Some(outcome),
            Err(TryRecvError::Disconnected) => {
                Some(WalkOutcome::Failed("probe thread died".to_owned()))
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

async fn collect_visible(
    app_name: String,
    window_title: String,
    timeout: Duration,
    stop: Arc<AtomicBool>,
) -> Result<Vec<VisibleNode>, String> {
    let deadline = Instant::now() + timeout;
    let a11y = connect_a11y_bus().await?;
    let mut last_error = String::from("application node never appeared");
    while Instant::now() < deadline {
        if stop.load(Ordering::Relaxed) {
            return Err("probe stopped by the smoke".to_owned());
        }
        match walk_app_nodes(&a11y, &app_name).await {
            Ok(nodes) => {
                let frame_found = nodes
                    .iter()
                    .any(|node| node.role == "frame" && node.name == window_title);
                if frame_found {
                    return Ok(nodes);
                }
                let frames: Vec<String> = nodes
                    .iter()
                    .filter(|node| node.role == "frame")
                    .map(|node| node.name.clone())
                    .collect();
                let buttons = nodes
                    .iter()
                    .filter(|node| node.role == "push button")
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

async fn walk_node(
    a11y: Connection,
    dest: String,
    path: OwnedObjectPath,
) -> Result<Walked, String> {
    let node_states = states_of(&a11y, &dest, &path).await?;
    if !states_showing_and_visible(&node_states) {
        return Ok((None, Vec::new()));
    }
    let role = role_name(&a11y, &dest, &path).await?;
    let label = string_property(&a11y, &dest, &path, "Name").await?;
    let text = text_content(&a11y, &dest, &path).await;
    let kids = children(&a11y, &dest, &path).await?;
    let node = VisibleNode {
        role,
        name: label,
        text,
        states: node_states,
    };
    Ok((Some(node), kids))
}

async fn walk_app_nodes(a11y: &Connection, app_name: &str) -> Result<Vec<VisibleNode>, String> {
    let root = root_path()?;
    let apps = children(a11y, "org.a11y.atspi.Registry", &root).await?;
    for (dest, path) in apps {
        let name = string_property(a11y, &dest, &path, "Name").await?;
        if name != app_name {
            continue;
        }
        let mut collected = Vec::new();
        // the application node itself carries no Showing state, so descent starts at its children
        let mut frontier = children(a11y, &dest, &path).await?;
        while !frontier.is_empty() && collected.len() < MAX_NODES {
            let mut settled = Vec::with_capacity(frontier.len());
            for chunk in frontier.chunks(WALK_BATCH) {
                let mut tasks = Vec::with_capacity(chunk.len());
                for (node_dest, node_path) in chunk {
                    tasks.push(tokio::spawn(walk_node(
                        a11y.clone(),
                        node_dest.clone(),
                        node_path.clone(),
                    )));
                }
                for task in tasks {
                    let joined = task
                        .await
                        .map_err(|_| format!("walk task ended for app {app_name}"))?;
                    settled.push(joined);
                }
            }
            let mut next = Vec::new();
            for outcome in settled {
                let (node, kids) = outcome?;
                if let Some(visible) = node {
                    collected.push(visible);
                }
                next.extend(kids);
            }
            frontier = next;
        }
        return Ok(collected);
    }
    Err(format!("app {app_name} not on the a11y bus"))
}

pub(crate) fn walk_visible_nodes(
    context: &glib::MainContext,
    log: &Rc<SmokeLog>,
    app_name: &str,
    window_title: &str,
    walk_timeout: Duration,
    bound: Duration,
) -> Option<Vec<VisibleNode>> {
    let mut probe =
        VisibleNodesProbe::start(app_name.to_owned(), window_title.to_owned(), walk_timeout);
    let slot: RefCell<Option<WalkOutcome>> = RefCell::new(None);
    settle(context, bound, || {
        if slot.borrow().is_some() {
            return true;
        }
        let outcome = probe.poll();
        if outcome.is_some() {
            *slot.borrow_mut() = outcome;
            return true;
        }
        false
    });
    probe.stop();
    match slot.borrow_mut().take() {
        Some(WalkOutcome::Nodes(nodes)) => Some(nodes),
        Some(WalkOutcome::Failed(reason)) => {
            log.check(false, &format!("visible walk failed: {reason}"));
            None
        }
        None => {
            log.check(false, "visible walk timed out");
            None
        }
    }
}

pub(crate) fn first_visible<'a>(nodes: &'a [VisibleNode], name: &str) -> Option<&'a VisibleNode> {
    nodes
        .iter()
        .find(|node| node.name == name && states_showing_and_visible(&node.states))
}

pub(crate) fn dump_named(nodes: &[VisibleNode], name: &str, when: &str) {
    for node in nodes.iter().filter(|node| node.name == name) {
        eprintln!(
            "atspi dump ({when}): role {:?} name {name:?} states {:?}",
            node.role, node.states
        );
    }
}

pub(crate) fn check_absent(log: &Rc<SmokeLog>, nodes: &[VisibleNode], name: &str, when: &str) {
    if first_visible(nodes, name).is_some() {
        log.check(false, &format!("a visible {name:?} node remained {when}"));
        dump_named(nodes, name, when);
    }
}

pub(crate) fn check_present(log: &Rc<SmokeLog>, nodes: &[VisibleNode], name: &str, when: &str) {
    if first_visible(nodes, name).is_none() {
        log.check(false, &format!("no visible {name:?} node {when}"));
        dump_named(nodes, name, when);
    }
}

#[cfg(test)]
mod tests {
    use super::states_showing_and_visible;

    #[test]
    fn both_bits_in_the_two_words_mean_visible() {
        assert!(states_showing_and_visible(&[1 << 25 | 1 << 30, 0]));
    }

    #[test]
    fn missing_showing_or_visible_fails() {
        assert!(!states_showing_and_visible(&[1 << 30, 0]));
        assert!(!states_showing_and_visible(&[1 << 25, 0]));
        assert!(!states_showing_and_visible(&[]));
        assert!(!states_showing_and_visible(&[0, 0]));
    }
}
