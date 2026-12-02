use super::{TreeWalk, WALK_CONCURRENCY, WalkProbe};
use crate::node::Node;
use atspi::StateSet;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex};

struct FakeNode {
    inspected: Option<Node>,
    children: Vec<usize>,
    panics: bool,
}

struct FakeProbe {
    nodes: HashMap<usize, FakeNode>,
    reads: Mutex<Vec<usize>>,
}

impl FakeProbe {
    fn new(entries: Vec<(usize, FakeNode)>) -> Arc<Self> {
        Arc::new(Self {
            nodes: entries.into_iter().collect(),
            reads: Mutex::new(Vec::new()),
        })
    }

    fn read_ids(&self) -> Vec<usize> {
        match self.reads.lock() {
            Ok(guard) => guard.clone(),
            Err(_) => Vec::new(),
        }
    }
}

impl WalkProbe for FakeProbe {
    type Item = usize;

    async fn read(&self, item: &Self::Item) -> (Option<Node>, Vec<Self::Item>) {
        tokio::task::yield_now().await;
        if let Ok(mut guard) = self.reads.lock() {
            guard.push(*item);
        }
        let Some(node) = self.nodes.get(item) else {
            return (None, Vec::new());
        };
        assert!(!node.panics, "fake read failure for node {item}");
        (node.inspected.clone(), node.children.clone())
    }
}

fn fake_node(role: &str, name: &str) -> FakeNode {
    FakeNode {
        inspected: Some(Node {
            role: role.to_owned(),
            name: name.to_owned(),
            states: StateSet::default(),
            interfaces: Vec::new(),
        }),
        children: Vec::new(),
        panics: false,
    }
}

fn unreadable_node(children: Vec<usize>) -> FakeNode {
    FakeNode {
        inspected: None,
        children,
        panics: false,
    }
}

fn panicking_node() -> FakeNode {
    FakeNode {
        inspected: Some(Node {
            role: "label".to_owned(),
            name: "boom".to_owned(),
            states: StateSet::default(),
            interfaces: Vec::new(),
        }),
        children: Vec::new(),
        panics: true,
    }
}

fn node_with_children(mut node: FakeNode, children: Vec<usize>) -> FakeNode {
    node.children = children;
    node
}

async fn collect_names(probe: Arc<FakeProbe>, roots: Vec<usize>) -> Vec<String> {
    let mut walk = TreeWalk::with_probe(probe, roots);
    let mut names = Vec::new();
    while let Some(item) = walk.next().await {
        names.push(item.inspected.name.clone());
        walk.expand(&item);
    }
    names.sort();
    names
}

#[tokio::test]
async fn a_failing_node_in_the_middle_does_not_end_the_walk() {
    let probe = FakeProbe::new(vec![
        (0, unreadable_node(vec![1])),
        (
            1,
            node_with_children(fake_node("label", "first"), vec![2, 3]),
        ),
        (2, unreadable_node(vec![4])),
        (3, node_with_children(fake_node("label", "third"), vec![5])),
        (4, fake_node("label", "under-failed-node")),
        (5, fake_node("label", "child")),
    ]);
    let names = collect_names(probe, vec![0]).await;
    assert_eq!(
        names,
        vec![
            "child".to_owned(),
            "first".to_owned(),
            "third".to_owned(),
            "under-failed-node".to_owned(),
        ]
    );
}

#[tokio::test]
async fn a_panicking_task_does_not_end_the_walk() {
    let probe = FakeProbe::new(vec![
        (
            0,
            node_with_children(fake_node("label", "root"), vec![1, 2]),
        ),
        (1, panicking_node()),
        (2, fake_node("label", "sibling")),
    ]);
    let names = collect_names(probe, vec![0]).await;
    assert!(names.contains(&"sibling".to_owned()), "{names:?}");
    assert!(!names.contains(&"boom".to_owned()), "{names:?}");
}

#[tokio::test]
async fn an_open_option_list_is_not_read_as_the_selected_value() {
    let probe = FakeProbe::new(vec![
        (
            0,
            node_with_children(fake_node("filler", "box"), vec![1, 2]),
        ),
        (1, fake_node("label", "notes.txt")),
        (
            2,
            node_with_children(fake_node("list", "options"), vec![3, 4]),
        ),
        (3, fake_node("list item", "notes.txt")),
        (4, fake_node("list item", "other.txt")),
    ]);
    let mut walk = TreeWalk::with_probe(probe.clone(), vec![0]);
    let mut texts: Vec<String> = Vec::new();
    while let Some(item) = walk.next().await {
        if item.inspected.role == "list" {
            continue;
        }
        if !item.inspected.name.is_empty() {
            texts.push(item.inspected.name.clone());
        }
        walk.expand(&item);
    }
    let unique: HashSet<&String> = texts.iter().collect();
    assert!(unique.contains(&"notes.txt".to_owned()));
    assert!(!unique.contains(&"other.txt".to_owned()));
    let reads = probe.read_ids();
    assert!(
        !reads.contains(&3),
        "option rows must never be read: {reads:?}"
    );
    assert!(
        !reads.contains(&4),
        "option rows must never be read: {reads:?}"
    );
}

#[tokio::test]
async fn a_tree_wider_than_the_concurrency_limit_is_walked_completely() {
    let breadth = WALK_CONCURRENCY * 4;
    let mut entries = Vec::new();
    let mut children = Vec::new();
    for index in 1..=breadth {
        children.push(index);
        entries.push((index, fake_node("label", &format!("row-{index}"))));
    }
    entries.insert(
        0,
        (0, node_with_children(fake_node("filler", "root"), children)),
    );
    let probe = FakeProbe::new(entries);
    let names = collect_names(probe, vec![0]).await;
    assert_eq!(names.len(), breadth + 1);
}

fn probe_tree() -> Vec<(usize, FakeNode)> {
    vec![
        (
            0,
            node_with_children(fake_node("filler", "root"), vec![1, 2, 3]),
        ),
        (
            1,
            node_with_children(fake_node("label", "first"), vec![11, 12]),
        ),
        (
            2,
            node_with_children(fake_node("label", "second"), vec![21]),
        ),
        (
            3,
            node_with_children(fake_node("label", "third"), vec![31, 32]),
        ),
        (11, fake_node("label", "dup")),
        (12, fake_node("label", "child-of-first")),
        (21, fake_node("label", "dup")),
        (31, fake_node("label", "child-of-third")),
        (32, fake_node("label", "last")),
    ]
}

async fn serial_names(probe: Arc<FakeProbe>, roots: Vec<usize>) -> Vec<String> {
    let mut queue: VecDeque<usize> = roots.into_iter().collect();
    let mut names = Vec::new();
    while let Some(item) = queue.pop_front() {
        let (inspected, children) = probe.read(&item).await;
        if let Some(node) = inspected {
            names.push(node.name);
        }
        queue.extend(children);
    }
    names
}

async fn parallel_names(probe: Arc<FakeProbe>, roots: Vec<usize>) -> Vec<String> {
    let mut walk = TreeWalk::with_probe(probe, roots);
    let mut names = Vec::new();
    while let Some(item) = walk.next().await {
        names.push(item.inspected.name.clone());
        walk.expand(&item);
    }
    names
}

#[tokio::test]
async fn a_parallel_walk_hands_off_in_the_serial_walk_order_every_time() {
    let expected = serial_names(FakeProbe::new(probe_tree()), vec![0]).await;
    assert_eq!(
        expected,
        vec![
            "root".to_owned(),
            "first".to_owned(),
            "second".to_owned(),
            "third".to_owned(),
            "dup".to_owned(),
            "child-of-first".to_owned(),
            "dup".to_owned(),
            "child-of-third".to_owned(),
            "last".to_owned(),
        ]
    );
    for round in 0..20 {
        let names = parallel_names(FakeProbe::new(probe_tree()), vec![0]).await;
        assert_eq!(
            names, expected,
            "round {round} drifted from the serial order"
        );
    }
}
