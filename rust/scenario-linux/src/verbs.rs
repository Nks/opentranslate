use crate::exec::Session;
use crate::scenario::{StepTarget, WaitSpec};
use crate::timeouts;
use crate::tree;

impl Session {
    pub async fn type_text(&self, into: &StepTarget, text: &str) -> Result<(), String> {
        let contents = self.resolved(text);
        let spin_target = self.binding.resolve_target(into).role == "spin button";
        let spin_value = spin_target.then(|| contents.parse::<f64>().ok()).flatten();
        self.retry(timeouts::STEP_TIMEOUT, || async {
            let Some(node) = self.locate_target_typeable(into).await? else {
                return Ok(None);
            };
            tree::set_editable_text(&node, &contents).await?;
            if let Some(value) = spin_value {
                tree::set_numeric_value(&node, value).await?;
                tokio::time::sleep(timeouts::PRESS_SETTLE).await;
            }
            Ok(Some(()))
        })
        .await
    }

    pub async fn press_target(&self, target: &StepTarget) -> Result<(), String> {
        self.retry(timeouts::STEP_TIMEOUT, || async {
            let Some(node) = self.locate_target_actionable(target).await? else {
                return Ok(None);
            };
            tree::press(&node).await?;
            // GTK dispatches the accessibility click after DoAction replies; reads issued sooner starve that source.
            tokio::time::sleep(timeouts::PRESS_SETTLE).await;
            Ok(Some(()))
        })
        .await
    }

    pub async fn wait_for(&self, wait: &WaitSpec) -> Result<(), String> {
        match wait {
            WaitSpec::Text(text) => {
                let needle = self.resolved(text);
                self.wait_text(&needle).await
            }
            WaitSpec::Target(target) => {
                self.retry(timeouts::STEP_TIMEOUT, || async {
                    Ok(self.locate_target_visible(target).await.map(|_| ()))
                })
                .await
            }
        }
    }

    async fn wait_text(&self, needle: &str) -> Result<(), String> {
        self.retry(timeouts::STEP_TIMEOUT, || async {
            for window in self.roots().await {
                if self.tree.visible_text_contains(&window, needle).await {
                    return Ok(Some(()));
                }
            }
            Ok(None)
        })
        .await
    }

    pub async fn expect_text(&self, target: Option<&StepTarget>, text: &str) -> Result<(), String> {
        let needle = self.resolved(text);
        match target {
            None => self.wait_text(&needle).await,
            Some(target) => {
                self.retry(timeouts::STEP_TIMEOUT, || async {
                    let Some(node) = self.locate_target(target).await else {
                        return Ok(None);
                    };
                    if self.tree.visible_text_contains(&node, &needle).await {
                        return Ok(Some(()));
                    }
                    Ok(None)
                })
                .await
            }
        }
    }

    pub async fn expect_enabled(
        &self,
        target: &StepTarget,
        enabled: bool,
        reason: &str,
    ) -> Result<(), String> {
        let needle = self.resolved(reason);
        self.retry(timeouts::STEP_TIMEOUT, || async {
            let Some(node) = self.locate_target(target).await else {
                return Ok(None);
            };
            let state_node = if target.role == "combobox" {
                tree::parent_of(&node, self.tree.bus())
                    .await
                    .unwrap_or_else(|| node.clone())
            } else {
                node.clone()
            };
            let inspected = tree::inspect(&state_node).await?;
            if tree::is_interactive_enabled(inspected.states) != enabled {
                return Ok(None);
            }
            if enabled || needle.is_empty() {
                return Ok(Some(()));
            }
            if node.description().await.unwrap_or_default() == needle {
                return Ok(Some(()));
            }
            if self.tree.visible_text_contains(&node, &needle).await {
                return Ok(Some(()));
            }
            if let Some(window) = self.window().await
                && self.tree.visible_text_contains(&window, &needle).await
            {
                return Ok(Some(()));
            }
            Ok(None)
        })
        .await
    }

    pub async fn expect_absent(&self, target: &StepTarget) -> Result<(), String> {
        let roles = self.target_roles(target);
        let name = self.target_name(target);
        let deadline = tokio::time::Instant::now() + timeouts::STEP_TIMEOUT;
        loop {
            let app_present = self.app_root().await.is_some();
            let frames = self.tree.app_windows().await;
            if let Some(gate_error) = absence_gate(app_present, frames.len()) {
                return Err(format!("expect-absent {name}: {gate_error}"));
            }
            let mut present = false;
            for window in &frames {
                for role in &roles {
                    if !self
                        .tree
                        .find_named_visible(window, role, &name)
                        .await
                        .is_empty()
                    {
                        present = true;
                        break;
                    }
                }
                if present {
                    break;
                }
            }
            if !present {
                return Ok(());
            }
            if tokio::time::Instant::now() > deadline {
                return Err(format!(
                    "expect-absent {name}: still present after {}ms",
                    timeouts::STEP_TIMEOUT.as_millis()
                ));
            }
            tokio::time::sleep(timeouts::POLL_INTERVAL).await;
        }
    }

    pub async fn expect_description(
        &self,
        target: &StepTarget,
        description: &str,
    ) -> Result<(), String> {
        let wanted = self.resolved(description);
        self.retry(timeouts::STEP_TIMEOUT, || async {
            let Some(node) = self.locate_target_visible(target).await else {
                return Ok(None);
            };
            let actual = node
                .description()
                .await
                .map_err(|error| format!("description read failed: {error}"))?;
            Ok(tree::exact_text_matches(&actual, &wanted).then_some(()))
        })
        .await
    }
}

fn absence_gate(app_present: bool, window_count: usize) -> Option<&'static str> {
    if !app_present {
        return Some("application gone from the accessibility tree, cannot confirm absence");
    }
    if window_count == 0 {
        return Some("no application window, cannot confirm absence");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::absence_gate;

    #[test]
    fn absence_needs_app_and_window() {
        assert!(absence_gate(true, 1).is_none());
        assert!(absence_gate(true, 2).is_none());
        assert!(absence_gate(false, 0).is_some());
        assert!(absence_gate(false, 3).is_some_and(|error| error.contains("gone")));
        assert!(absence_gate(true, 0).is_some_and(|error| error.contains("window")));
    }
}
