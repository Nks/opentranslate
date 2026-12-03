use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::atspi_reader::{connect_a11y_bus, walk_app_nodes};
use crate::smoke_support::{SmokeLog, settle};

const HARD_SLACK: Duration = Duration::from_secs(5);
const VISIBILITY_MIN_SAMPLED_NODES: usize = 24;
const SHOWING_BIT: u32 = 1 << 25;
const VISIBLE_BIT: u32 = 1 << 30;

#[must_use]
pub(crate) fn states_showing(states: &[u32]) -> bool {
    states.first().is_some_and(|word| *word & SHOWING_BIT != 0)
}

#[must_use]
pub(crate) fn states_contain_visible(states: &[u32]) -> bool {
    states.first().is_some_and(|word| *word & VISIBLE_BIT != 0)
}

#[must_use]
pub(crate) fn node_passes_extents(role: &str, states: &[u32], width: i32, height: i32) -> bool {
    if role == "frame" {
        return true;
    }
    states_contain_visible(states) && width > 0 && height > 0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum VisibilityRule {
    StateBelowFrame,
    ExtentsBelowFrame,
}

#[derive(Clone, Copy)]
pub(crate) struct VisibilitySample {
    pub(crate) is_frame: bool,
    pub(crate) showing: bool,
}

pub(crate) struct VisibleNode {
    pub(crate) role: String,
    pub(crate) name: String,
    pub(crate) text: String,
    pub(crate) states: Vec<u32>,
}

#[must_use]
pub(crate) fn classify_visibility(samples: &[VisibilitySample]) -> Option<VisibilityRule> {
    let showing_frames = samples
        .iter()
        .filter(|sample| sample.is_frame && sample.showing)
        .count();
    let showing_below_frame = samples
        .iter()
        .filter(|sample| !sample.is_frame && sample.showing)
        .count();
    if showing_below_frame > 0 {
        return Some(VisibilityRule::StateBelowFrame);
    }
    if showing_frames > 0 && samples.len() >= VISIBILITY_MIN_SAMPLED_NODES {
        return Some(VisibilityRule::ExtentsBelowFrame);
    }
    None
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
            let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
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
    let mut rule: Option<VisibilityRule> = None;
    let mut last_error = String::from("application node never appeared");
    while Instant::now() < deadline {
        if stop.load(Ordering::Relaxed) {
            return Err("probe stopped by the smoke".to_owned());
        }
        let walk_rule = rule.unwrap_or(VisibilityRule::ExtentsBelowFrame);
        match walk_app_nodes(&a11y, &app_name, walk_rule).await {
            Ok((nodes, samples)) => {
                if rule.is_none() {
                    rule = classify_visibility(&samples);
                }
                let frame_found = nodes
                    .iter()
                    .any(|node| node.role == "frame" && node.name == window_title);
                if frame_found && rule == Some(walk_rule) {
                    return Ok(nodes);
                }
                last_error = if frame_found {
                    format!("visibility rule undecided; nodes {}", nodes.len())
                } else {
                    format!("window {window_title:?} missing; nodes {}", nodes.len())
                };
            }
            Err(reason) => last_error = reason,
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    Err(last_error)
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
    nodes.iter().find(|node| node.name == name)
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
    use super::{
        VisibilityRule, VisibilitySample, classify_visibility, node_passes_extents,
        states_contain_visible, states_showing,
    };

    fn sample(is_frame: bool, showing: bool) -> VisibilitySample {
        VisibilitySample { is_frame, showing }
    }

    fn tree(showing_children: usize, hidden_children: usize) -> Vec<VisibilitySample> {
        let mut samples = vec![sample(true, true)];
        samples.extend((0..showing_children).map(|_| sample(false, true)));
        samples.extend((0..hidden_children).map(|_| sample(false, false)));
        samples
    }

    #[test]
    fn each_state_bit_reads_only_its_own_word() {
        assert!(states_showing(&[1 << 25, 0]) && states_contain_visible(&[1 << 30, 0]));
        assert!(!states_showing(&[1 << 30, 0]));
        assert!(!states_contain_visible(&[1 << 25, 0]));
        assert!(!states_showing(&[]));
        assert!(!states_contain_visible(&[0, 0]));
    }

    #[test]
    fn showing_children_keep_the_state_rule_and_a_showing_frame_alone_selects_extents() {
        assert_eq!(
            classify_visibility(&tree(30, 10)),
            Some(VisibilityRule::StateBelowFrame)
        );
        assert_eq!(
            classify_visibility(&tree(0, 40)),
            Some(VisibilityRule::ExtentsBelowFrame)
        );
    }

    #[test]
    fn a_tree_without_a_showing_frame_or_enough_nodes_stays_undecided() {
        let no_showing: Vec<VisibilitySample> = (0..40).map(|_| sample(false, false)).collect();
        assert_eq!(classify_visibility(&no_showing), None);
        assert_eq!(classify_visibility(&tree(0, 3)), None);
    }

    #[test]
    fn the_extents_rule_keeps_frames_and_positive_visible_area() {
        let shown = [1_u32 | (1 << 30), 0];
        let unseen = [0_u32, 0];
        assert!(node_passes_extents("frame", &[], 0, 0));
        assert!(node_passes_extents("label", &shown, 120, 20));
        assert!(!node_passes_extents("label", &shown, 0, 0));
        assert!(!node_passes_extents("label", &unseen, 120, 20));
    }
}
