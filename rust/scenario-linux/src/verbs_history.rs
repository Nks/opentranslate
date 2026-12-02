use crate::actionable::row_counts_match;
use crate::exec::{HISTORY_OPEN_BUTTON, HISTORY_WINDOW_TITLE, Session};
use crate::node::walk_children;
use crate::scenario::StepTarget;
use crate::timeouts;
use crate::tree;
use crate::tree_walk::node_is_visible;

impl Session {
    pub async fn expect_history_rows(&self, count: u64) -> Result<(), String> {
        let outcome = self
            .retry(timeouts::STEP_TIMEOUT, || async {
                self.reload_history_window().await?;
                Ok(history_rows_satisfied(self.count_history_rows().await, count).then_some(()))
            })
            .await;
        if let Err(error) = outcome {
            let found = self.count_history_rows().await.unwrap_or_default();
            return Err(format!(
                "history rows: expected {count}, found {found} ({error})"
            ));
        }
        Ok(())
    }

    async fn reload_history_window(&self) -> Result<(), String> {
        let open_target = StepTarget {
            role: "button".to_owned(),
            name: HISTORY_OPEN_BUTTON.to_owned(),
        };
        let Some(button) = self.locate_target_actionable(&open_target).await? else {
            return Err("history button not found in main window".to_owned());
        };
        tree::press(&button).await?;
        tokio::time::sleep(timeouts::PRESS_SETTLE).await;
        if self.tree.find_window(HISTORY_WINDOW_TITLE).await.is_none() {
            return Err("history window is not open".to_owned());
        }
        Ok(())
    }

    pub async fn count_history_rows(&self) -> Option<usize> {
        let window = self.tree.find_window(HISTORY_WINDOW_TITLE).await?;
        let mut rows = 0_usize;
        for list in self.tree.find_named_visible(&window, "list", "").await {
            for row in walk_children(&list, self.tree.bus()).await {
                if tree::inspect(&row)
                    .await
                    .is_ok_and(|inspected| row_is_list_item(&inspected.role, inspected.states))
                {
                    rows += 1;
                }
            }
        }
        Some(rows)
    }
}

#[must_use]
pub fn history_rows_satisfied(found: Option<usize>, expected: u64) -> bool {
    found.is_some_and(|rows| row_counts_match(rows, expected))
}

#[must_use]
pub fn row_is_list_item(role: &str, states: atspi::StateSet) -> bool {
    role == "list item" && node_is_visible(states)
}

#[cfg(test)]
mod tests {
    use super::{history_rows_satisfied, row_is_list_item};
    use atspi::{State, StateSet};

    fn states(with: &[State]) -> StateSet {
        let mut set = StateSet::default();
        for state in with {
            set.insert(*state);
        }
        set
    }

    #[test]
    fn history_count_must_match_after_window_reload() {
        assert!(history_rows_satisfied(Some(1), 1));
        assert!(history_rows_satisfied(Some(0), 0));
        assert!(!history_rows_satisfied(Some(0), 1));
        assert!(!history_rows_satisfied(None, 1));
        assert!(!history_rows_satisfied(Some(2), 1));
    }

    #[test]
    fn only_visible_list_items_count_as_rows() {
        let shown = states(&[State::Showing, State::Visible]);
        let hidden = states(&[State::Visible]);
        assert!(row_is_list_item("list item", shown));
        assert!(!row_is_list_item("list item", hidden));
        assert!(!row_is_list_item("label", shown));
    }
}
