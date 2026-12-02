use crate::atspi_visible::{VisibleNode, dump_named};
use crate::copy as root_copy;
use crate::documents::copy as docs_copy;
use crate::smoke_support::SmokeLog;

pub(crate) const SHORT_TEXT: &str = "Smoke marker short alert";
pub(crate) const DETAIL_TEXT: &str = "Smoke marker full detail";
pub(crate) const UNKNOWN_CATEGORY_TEXT: &str = "Unknown error";
pub(crate) const SUPPORTED_FORMATS: [&str; 2] = [".txt", ".pdf"];

const EXPECTED_NODES: [(&str, &str); 3] = [
    ("label", docs_copy::ERROR_CATEGORY_ACCESSIBLE),
    ("panel", docs_copy::CAPABILITY_ACCESSIBLE),
    ("panel", docs_copy::SUPPORTED_FORMATS_ACCESSIBLE),
];

pub(crate) fn node_with(nodes: &[VisibleNode], role: &str, name: &str) -> bool {
    nodes
        .iter()
        .any(|node| node.role == role && node.name == name)
}

fn named_labels<'a>(nodes: &'a [VisibleNode], name: &str) -> Vec<&'a VisibleNode> {
    nodes
        .iter()
        .filter(|node| node.role == "label" && node.name == name)
        .collect()
}

fn check_text(log: &SmokeLog, found: &[&VisibleNode], expected: &str, what: &str) {
    for node in found {
        log.check(
            node.text == expected,
            &format!("{what} no longer carries its visible text"),
        );
    }
}

pub(crate) fn check_available(log: &SmokeLog, nodes: &[VisibleNode], translating_text: &str) {
    let mut missing: Vec<String> = Vec::new();
    for (role, name) in EXPECTED_NODES {
        if !node_with(nodes, role, name) {
            missing.push(format!("{role} named {name:?}"));
        }
    }
    let details = named_labels(nodes, root_copy::FULL_ERROR_DETAIL_LABEL);
    let translating = named_labels(nodes, docs_copy::TRANSLATING_PROGRESS_ACCESSIBLE);
    let category = named_labels(nodes, docs_copy::ERROR_CATEGORY_ACCESSIBLE);
    let fallback = docs_copy::CAPABILITY_AVAILABLE_FALLBACK;
    if details.len() < 2 {
        missing.push(format!(
            "two labels named {:?}, found {}",
            root_copy::FULL_ERROR_DETAIL_LABEL,
            details.len()
        ));
    }
    if translating.is_empty() {
        let name = docs_copy::TRANSLATING_PROGRESS_ACCESSIBLE;
        missing.push(format!("label named {name:?}"));
    }
    for problem in &missing {
        log.check(false, &format!("no {problem} over AT-SPI"));
    }
    if !missing.is_empty() {
        dump_named(nodes, docs_copy::CAPABILITY_ACCESSIBLE, "available walk");
    }
    check_text(
        log,
        &category,
        UNKNOWN_CATEGORY_TEXT,
        "the Error category node",
    );
    check_text(log, &details, DETAIL_TEXT, "a Full error detail node");
    check_text(
        log,
        &translating,
        translating_text,
        "the Translating document node",
    );
    log.check(
        nodes.iter().any(|node| node.role == "status bar"),
        "the capability group no longer exposes its status role over AT-SPI",
    );
    log.check(
        !node_with(nodes, "label", UNKNOWN_CATEGORY_TEXT),
        "a label still reports the visible category text as its name",
    );
    log.check(
        !node_with(nodes, "label", DETAIL_TEXT),
        "a label still reports the visible detail text as its name",
    );
    log.check(
        !node_with(nodes, "status bar", fallback),
        "the capability status bar still reports its message as its name",
    );
    log.check(
        node_with(nodes, "label", SHORT_TEXT),
        "the error short text left the visible AT-SPI tree",
    );
    for format in SUPPORTED_FORMATS {
        log.check(
            node_with(nodes, "label", format),
            &format!("the supported format badge {format:?} left the visible AT-SPI tree"),
        );
    }
}

pub(crate) fn check_capability_named(
    log: &SmokeLog,
    nodes: &[VisibleNode],
    message: &str,
    when: &str,
) {
    let named = nodes
        .iter()
        .filter(|node| node.name == docs_copy::CAPABILITY_ACCESSIBLE)
        .count();
    log.check(
        named == 1,
        &format!(
            "nodes named {:?} {when}: {named}",
            docs_copy::CAPABILITY_ACCESSIBLE
        ),
    );
    let readable = nodes
        .iter()
        .any(|node| node.role == "label" && (node.name == message || node.text == message));
    log.check(
        readable,
        &format!("the capability message {message:?} is not readable over AT-SPI {when}"),
    );
}

pub(crate) fn check_selected_document(
    log: &SmokeLog,
    nodes: &[VisibleNode],
    chosen: bool,
    when: &str,
) {
    let found = nodes
        .iter()
        .any(|node| node.name == docs_copy::SELECTED_DOCUMENT_ACCESSIBLE);
    log.check(
        found == chosen,
        &format!(
            "the name {:?} was {}exposed {when}",
            docs_copy::SELECTED_DOCUMENT_ACCESSIBLE,
            if found { "" } else { "not " }
        ),
    );
}
