use atspi::proxy::accessible::AccessibleProxy;

use crate::actionable::row_counts_match;
use crate::exec::{HISTORY_OPEN_BUTTON, HISTORY_WINDOW_TITLE, Session};
use crate::node::walk_children;
use crate::scenario::StepTarget;
use crate::timeouts;
use crate::tree;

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
                if self.is_list_item_row(&row).await {
                    rows += 1;
                }
            }
        }
        Some(rows)
    }

    async fn is_list_item_row(&self, row: &AccessibleProxy<'static>) -> bool {
        let Ok(inspected) = tree::inspect(row).await else {
            return false;
        };
        inspected.role == "list item"
            && self
                .tree
                .node_is_visible(&inspected, row)
                .await
                .unwrap_or(false)
    }
}

#[must_use]
pub fn history_rows_satisfied(found: Option<usize>, expected: u64) -> bool {
    found.is_some_and(|rows| row_counts_match(rows, expected))
}

#[cfg(test)]
mod tests {
    use super::history_rows_satisfied;

    #[test]
    fn history_count_must_match_after_window_reload() {
        assert!(history_rows_satisfied(Some(1), 1));
        assert!(history_rows_satisfied(Some(0), 0));
        assert!(!history_rows_satisfied(Some(0), 1));
        assert!(!history_rows_satisfied(None, 1));
        assert!(!history_rows_satisfied(Some(2), 1));
    }
}
