use std::collections::VecDeque;
use std::sync::OnceLock;

use atspi::State;
use atspi::connection::AccessibilityConnection;
use atspi::proxy::accessible::AccessibleProxy;
use atspi::zbus::Connection;

use crate::node::{Node, walk_children};
use crate::timeouts;
use crate::visibility::{
    VISIBILITY_CLASSIFY_TIMEOUT, VISIBILITY_SCAN_NODE_LIMIT, VisibilityRule, VisibilitySample,
    classify_visibility, rule_node_is_visible,
};

#[must_use]
pub fn normalize_text(text: &str) -> String {
    text.split_whitespace().collect::<Vec<&str>>().join(" ")
}

#[must_use]
pub fn exact_text_matches(actual: &str, expected: &str) -> bool {
    normalize_text(actual) == normalize_text(expected)
}

pub use crate::keyboard::{KEY_ENTER, press_key, press_key_combo};
pub use crate::node::{
    action_names, inspect, is_interactive_enabled, numeric_value, press, proxy_from_ref,
    set_editable_text, set_numeric_value, text_content,
};

pub struct Tree {
    connection: AccessibilityConnection,
    bus: &'static Connection,
    visibility_rule: OnceLock<VisibilityRule>,
}

impl Tree {
    pub async fn connect() -> Result<Self, String> {
        let connection = AccessibilityConnection::new()
            .await
            .map_err(|error| format!("atspi connect failed: {error}"))?;
        let bus: &'static Connection = Box::leak(Box::new(connection.connection().clone()));
        Ok(Self {
            connection,
            bus,
            visibility_rule: OnceLock::new(),
        })
    }

    #[must_use]
    pub fn visibility_rule(&self) -> VisibilityRule {
        self.visibility_rule
            .get()
            .copied()
            .unwrap_or(VisibilityRule::StateBelowFrame)
    }

    pub async fn ensure_visibility_rule(&self) {
        if self.visibility_rule.get().is_some() {
            return;
        }
        let deadline = tokio::time::Instant::now() + VISIBILITY_CLASSIFY_TIMEOUT;
        loop {
            let samples = self.visibility_samples().await;
            if let Some(rule) = classify_visibility(&samples) {
                let _ = self.visibility_rule.set(rule);
                eprintln!(
                    "scenario-linux: visibility rule {rule:?} from {} sampled nodes",
                    samples.len()
                );
                return;
            }
            if tokio::time::Instant::now() > deadline {
                eprintln!(
                    "scenario-linux: visibility rule undecided after {} sampled nodes, keeping Showing and Visible",
                    samples.len()
                );
                return;
            }
            tokio::time::sleep(timeouts::POLL_INTERVAL).await;
        }
    }

    async fn visibility_samples(&self) -> Vec<VisibilitySample> {
        let mut samples = Vec::new();
        let mut queue: VecDeque<AccessibleProxy<'static>> =
            self.app_proxies().await.into_iter().collect();
        while let Some(node) = queue.pop_front() {
            if samples.len() >= VISIBILITY_SCAN_NODE_LIMIT {
                break;
            }
            if let Ok(inspected) = inspect(&node).await {
                samples.push(VisibilitySample {
                    is_frame: inspected.role == "frame",
                    showing: inspected.states.contains(State::Showing),
                });
            }
            queue.extend(walk_children(&node, self.bus).await);
        }
        samples
    }

    pub async fn node_is_visible(
        &self,
        inspected: &Node,
        proxy: &AccessibleProxy<'static>,
    ) -> Result<bool, String> {
        rule_node_is_visible(self.visibility_rule(), inspected, proxy).await
    }

    pub async fn app_proxies(&self) -> Vec<AccessibleProxy<'static>> {
        let Ok(desktop) = self
            .connection
            .root_accessible_on_registry()
            .await
            .map_err(|error| eprintln!("atspi desktop root: {error}"))
        else {
            return Vec::new();
        };
        walk_children(&desktop, self.bus).await
    }

    pub async fn find_window(&self, title: &str) -> Option<AccessibleProxy<'static>> {
        for app in self.app_proxies().await {
            if let Some(frame) = find_role_named(&app, "frame", title, self.bus).await {
                return Some(frame);
            }
        }
        None
    }

    pub async fn poll_window(&self, title: &str) -> Result<AccessibleProxy<'static>, String> {
        let deadline = tokio::time::Instant::now() + timeouts::APP_LAUNCH_TIMEOUT;
        loop {
            if let Some(found) = self.find_window(title).await {
                return Ok(found);
            }
            if tokio::time::Instant::now() > deadline {
                return Err(format!("no window titled {title:?} within launch timeout"));
            }
            tokio::time::sleep(timeouts::POLL_INTERVAL).await;
        }
    }

    #[must_use]
    pub fn bus(&self) -> &'static Connection {
        self.bus
    }

    pub async fn find_named(
        &self,
        root: &AccessibleProxy<'static>,
        role: &str,
        name: &str,
    ) -> Vec<AccessibleProxy<'static>> {
        let mut found = Vec::new();
        let mut walk = crate::walk::AtspiWalk::new(root, self.bus);
        while let Some(item) = walk.next().await {
            if item.inspected.role == role && exact_text_matches(&item.inspected.name, name) {
                found.push(item.proxy.clone());
            }
            walk.expand(&item);
        }
        found
    }

    pub async fn dump(&self, root: &AccessibleProxy<'static>) -> Vec<String> {
        let mut lines = Vec::new();
        dump_into(root, 0, self.bus, &mut lines).await;
        lines.truncate(timeouts::TREE_DUMP_LINE_LIMIT);
        lines
    }
}

async fn find_role_named(
    app: &AccessibleProxy<'static>,
    role: &str,
    name: &str,
    bus: &'static Connection,
) -> Option<AccessibleProxy<'static>> {
    let mut stack = vec![app.clone()];
    let mut visited = 0_usize;
    while let Some(node) = stack.pop() {
        visited += 1;
        if visited > timeouts::TREE_NODE_LIMIT {
            return None;
        }
        let Ok(inspected) = inspect(&node).await else {
            continue;
        };
        if inspected.role == role && exact_text_matches(&inspected.name, name) {
            return Some(node);
        }
        stack.extend(walk_children(&node, bus).await);
    }
    None
}

async fn dump_into(
    node_proxy: &AccessibleProxy<'_>,
    depth: usize,
    bus: &'static Connection,
    lines: &mut Vec<String>,
) {
    if lines.len() >= timeouts::TREE_DUMP_LINE_LIMIT {
        return;
    }
    let Ok(inspected) = inspect(node_proxy).await else {
        return;
    };
    let description = node_proxy.description().await.unwrap_or_default();
    let help_text = node_proxy.help_text().await.unwrap_or_default();
    let states = format!("{:?}", inspected.states);
    let actions = action_names(node_proxy).await;
    lines.push(format!(
        "{}{}|{}|desc={description}|help={help_text}|states={states}|actions={actions}|{:?}",
        "  ".repeat(depth),
        inspected.role,
        inspected.name,
        inspected.interfaces
    ));
    for child in walk_children(node_proxy, bus).await {
        Box::pin(dump_into(&child, depth + 1, bus, lines)).await;
    }
}

pub async fn subtree_contains_path(
    node_proxy: &AccessibleProxy<'_>,
    needle: &atspi::zbus::zvariant::ObjectPath<'_>,
    bus: &'static Connection,
) -> bool {
    let mut nodes = vec![node_proxy.clone()];
    let mut seen = 0_usize;
    while let Some(current) = nodes.pop() {
        seen += 1;
        if seen > timeouts::TREE_NODE_LIMIT {
            return false;
        }
        if current.inner().path() == needle {
            return true;
        }
        nodes.extend(walk_children(&current, bus).await);
    }
    false
}

pub async fn parent_of(
    node_proxy: &AccessibleProxy<'_>,
    bus: &'static Connection,
) -> Option<AccessibleProxy<'static>> {
    let object_ref = node_proxy.parent().await.ok()?;
    if object_ref.is_null() {
        return None;
    }
    proxy_from_ref(&object_ref, bus).await.ok()
}

#[cfg(test)]
mod tests {
    use super::exact_text_matches;

    #[test]
    fn exact_match_trims_and_collapses_whitespace() {
        assert!(exact_text_matches("  LibreTranslate ", "LibreTranslate"));
        assert!(exact_text_matches(
            "Google  Cloud\nTranslation",
            "Google Cloud Translation"
        ));
    }

    #[test]
    fn exact_match_rejects_substrings_and_case_difference() {
        assert!(!exact_text_matches("English (United Kingdom)", "English"));
        assert!(!exact_text_matches("Spanish", "spanish"));
        assert!(!exact_text_matches("Auto Detect Mode", "Auto Detect"));
    }

    #[test]
    fn exact_match_accepts_empty_against_empty() {
        assert!(exact_text_matches("", "   "));
        assert!(!exact_text_matches("", "x"));
    }
}
