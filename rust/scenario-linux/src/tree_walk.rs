use atspi::State;
use atspi::StateSet;
use atspi::proxy::accessible::AccessibleProxy;

use crate::node::{inspect, matchable_text, path_of, text_content, walk_children};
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
            for child in walk_children(&app, self.bus()).await {
                if let Ok(inspected) = inspect(&child).await
                    && (inspected.role == "frame" || inspected.role == "dialog")
                {
                    windows.push(child);
                }
            }
        }
        windows
    }

    pub async fn displayed_text(&self, root: &AccessibleProxy<'static>) -> String {
        let mut parts = Vec::new();
        let mut walk = crate::walk::AtspiWalk::from_children(
            walk_children(root, self.bus()).await,
            self.bus(),
        );
        while let Some(item) = walk.next().await {
            if !node_is_visible(item.inspected.states) {
                continue;
            }
            if !item.inspected.name.is_empty() {
                parts.push(item.inspected.name.clone());
            } else if let Ok(text) = text_content(&item.proxy).await
                && !text.is_empty()
            {
                parts.push(text);
            }
            walk.expand(&item);
        }
        normalize_text(&parts.join(" "))
    }

    pub async fn selection_text(&self, root: &AccessibleProxy<'static>) -> String {
        let mut parts = Vec::new();
        let mut walk = crate::walk::AtspiWalk::from_children(
            walk_children(root, self.bus()).await,
            self.bus(),
        );
        while let Some(item) = walk.next().await {
            if !node_is_visible(item.inspected.states) || item.inspected.role == "list" {
                continue;
            }
            if !item.inspected.name.is_empty() {
                parts.push(item.inspected.name.clone());
            } else if let Ok(text) = text_content(&item.proxy).await
                && !text.is_empty()
            {
                parts.push(text);
            }
            walk.expand(&item);
        }
        normalize_text(&parts.join(" "))
    }

    pub async fn label_entries(&self, root: &AccessibleProxy<'static>) -> Vec<(String, String)> {
        let mut entries: Vec<(String, String)> = Vec::new();
        let mut walk = crate::walk::AtspiWalk::from_children(
            walk_children(root, self.bus()).await,
            self.bus(),
        );
        while let Some(item) = walk.next().await {
            if item.inspected.role == "list" || !node_is_visible(item.inspected.states) {
                continue;
            }
            let text = if item.inspected.name.is_empty() {
                text_content(&item.proxy).await.unwrap_or_default()
            } else {
                item.inspected.name.clone()
            };
            if !text.is_empty() {
                entries.push((path_of(&item.proxy), text));
            }
            walk.expand(&item);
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
        let mut walk = crate::walk::AtspiWalk::new(root, self.bus());
        while let Some(item) = walk.next().await {
            if !node_is_visible(item.inspected.states) {
                continue;
            }
            if item.inspected.name.contains(needle) {
                return true;
            }
            if let Ok(text) = matchable_text(&item.proxy, &item.inspected.name).await
                && text.contains(needle)
            {
                return true;
            }
            walk.expand(&item);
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
        let mut walk = crate::walk::AtspiWalk::new(root, self.bus());
        while let Some(item) = walk.next().await {
            if !node_is_visible(item.inspected.states) {
                continue;
            }
            if item.inspected.role == role && exact_text_matches(&item.inspected.name, name) {
                found.push(item.proxy.clone());
            }
            walk.expand(&item);
        }
        found
    }
}

impl Tree {
    pub async fn find_named_visible_any(
        &self,
        root: &AccessibleProxy<'static>,
        roles: &[String],
        name: &str,
    ) -> Vec<AccessibleProxy<'static>> {
        let mut found = Vec::new();
        let mut walk = crate::walk::AtspiWalk::new(root, self.bus());
        while let Some(item) = walk.next().await {
            if !node_is_visible(item.inspected.states) {
                continue;
            }
            if roles.contains(&item.inspected.role)
                && exact_text_matches(&item.inspected.name, name)
            {
                found.push(item.proxy.clone());
            }
            walk.expand(&item);
        }
        found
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
