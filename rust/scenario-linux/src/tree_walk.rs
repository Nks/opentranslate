use atspi::State;
use atspi::StateSet;
use atspi::proxy::accessible::AccessibleProxy;
use atspi::zbus::Connection;

use crate::node::{inspect, matchable_text, path_of, text_content, walk_children};
use crate::timeouts;
use crate::tree::{Tree, exact_text_matches, normalize_text};

#[must_use]
pub fn node_is_visible(states: StateSet) -> bool {
    states.contains(State::Showing) && states.contains(State::Visible)
}

#[must_use]
pub fn accessible_match_text(
    name: &str,
    contents: Option<&str>,
    placeholder: Option<&str>,
) -> String {
    let mut parts = vec![name];
    if let Some(text) = contents {
        parts.push(text);
    }
    if let Some(text) = placeholder {
        parts.push(text);
    }
    parts.join("\n")
}

impl Tree {
    pub async fn app_windows(&self) -> Vec<AccessibleProxy<'static>> {
        let mut windows = Vec::new();
        for app in self.app_proxies().await {
            collect_role(&app, "frame", self.bus(), &mut windows).await;
            collect_role(&app, "dialog", self.bus(), &mut windows).await;
        }
        windows
    }

    pub async fn displayed_text(&self, root: &AccessibleProxy<'static>) -> String {
        let mut parts = Vec::new();
        let mut stack = walk_children(root, self.bus()).await;
        let mut visited = 0_usize;
        while let Some(node) = stack.pop() {
            visited += 1;
            if visited > timeouts::TREE_NODE_LIMIT {
                break;
            }
            let Ok(inspected) = inspect(&node).await else {
                continue;
            };
            if !node_is_visible(inspected.states) {
                continue;
            }
            if !inspected.name.is_empty() {
                parts.push(inspected.name);
            } else if let Ok(text) = text_content(&node).await
                && !text.is_empty()
            {
                parts.push(text);
            }
            stack.extend(walk_children(&node, self.bus()).await);
        }
        normalize_text(&parts.join(" "))
    }

    pub async fn selection_text(&self, root: &AccessibleProxy<'static>) -> String {
        let mut parts = Vec::new();
        let mut stack = walk_children(root, self.bus()).await;
        let mut visited = 0_usize;
        while let Some(node) = stack.pop() {
            visited += 1;
            if visited > timeouts::TREE_NODE_LIMIT {
                break;
            }
            let Ok(inspected) = inspect(&node).await else {
                continue;
            };
            if !node_is_visible(inspected.states) || inspected.role == "list" {
                continue;
            }
            if !inspected.name.is_empty() {
                parts.push(inspected.name);
            } else if let Ok(text) = text_content(&node).await
                && !text.is_empty()
            {
                parts.push(text);
            }
            stack.extend(walk_children(&node, self.bus()).await);
        }
        normalize_text(&parts.join(" "))
    }

    pub async fn label_entries(&self, root: &AccessibleProxy<'static>) -> Vec<(String, String)> {
        let mut entries: Vec<(String, String)> = Vec::new();
        let mut stack = walk_children(root, self.bus()).await;
        let mut visited = 0_usize;
        while let Some(current) = stack.pop() {
            visited += 1;
            if visited > timeouts::TREE_NODE_LIMIT {
                break;
            }
            let Ok(inspected) = inspect(&current).await else {
                continue;
            };
            if inspected.role == "list" || !node_is_visible(inspected.states) {
                continue;
            }
            let text = if inspected.name.is_empty() {
                text_content(&current).await.unwrap_or_default()
            } else {
                inspected.name
            };
            if !text.is_empty() {
                entries.push((path_of(&current), text));
            }
            stack.extend(walk_children(&current, self.bus()).await);
        }
        entries
    }

    pub async fn row_text(&self, row: &AccessibleProxy<'static>) -> Option<String> {
        let inspected = inspect(row).await.ok()?;
        if !inspected.name.is_empty() {
            return Some(inspected.name);
        }
        self.label_entries(row)
            .await
            .into_iter()
            .next()
            .map(|(_, text)| text)
    }

    pub async fn visible_text_contains(
        &self,
        root: &AccessibleProxy<'static>,
        needle: &str,
    ) -> bool {
        let mut stack = vec![root.clone()];
        let mut visited = 0_usize;
        while let Some(node) = stack.pop() {
            visited += 1;
            if visited > timeouts::TREE_NODE_LIMIT {
                return false;
            }
            let Ok(inspected) = inspect(&node).await else {
                continue;
            };
            if !node_is_visible(inspected.states) {
                continue;
            }
            if let Ok(text) = matchable_text(&node).await
                && text.contains(needle)
            {
                return true;
            }
            stack.extend(walk_children(&node, self.bus()).await);
        }
        false
    }

    pub async fn find_named_visible(
        &self,
        root: &AccessibleProxy<'static>,
        role: &str,
        name: &str,
    ) -> Vec<AccessibleProxy<'static>> {
        let mut found = Vec::new();
        let mut stack = vec![root.clone()];
        let mut visited = 0_usize;
        while let Some(node) = stack.pop() {
            visited += 1;
            if visited > timeouts::TREE_NODE_LIMIT {
                break;
            }
            let Ok(inspected) = inspect(&node).await else {
                continue;
            };
            if !node_is_visible(inspected.states) {
                continue;
            }
            if inspected.role == role && exact_text_matches(&inspected.name, name) {
                found.push(node.clone());
            }
            stack.extend(walk_children(&node, self.bus()).await);
        }
        found
    }
}

async fn collect_role(
    node: &AccessibleProxy<'static>,
    role: &str,
    bus: &'static Connection,
    found: &mut Vec<AccessibleProxy<'static>>,
) {
    let mut stack = vec![node.clone()];
    let mut visited = 0_usize;
    while let Some(current) = stack.pop() {
        visited += 1;
        if visited > timeouts::TREE_NODE_LIMIT {
            return;
        }
        if let Ok(inspected) = inspect(&current).await
            && inspected.role == role
        {
            found.push(current.clone());
        }
        stack.extend(walk_children(&current, bus).await);
    }
}

#[cfg(test)]
mod tests {
    use super::{accessible_match_text, node_is_visible};
    use atspi::{State, StateSet};

    fn states_with(states: &[State]) -> StateSet {
        let mut set = StateSet::default();
        for state in states {
            set.insert(*state);
        }
        set
    }

    #[test]
    fn visible_needs_showing_and_visible() {
        assert!(node_is_visible(states_with(&[
            State::Showing,
            State::Visible
        ])));
        assert!(!node_is_visible(states_with(&[State::Visible])));
        assert!(!node_is_visible(states_with(&[State::Showing])));
        assert!(!node_is_visible(states_with(&[State::Sensitive])));
    }

    #[test]
    fn match_text_ignores_unmatched_fields_and_keeps_placeholder() {
        let text = accessible_match_text(
            "Source text",
            Some("Hello"),
            Some("Type or paste text here..."),
        );
        assert!(text.contains("Source text"));
        assert!(text.contains("Hello"));
        assert!(text.contains("Type or paste text here..."));
        let no_contents = accessible_match_text("Ready", None, None);
        assert_eq!(no_contents, "Ready");
    }
}
