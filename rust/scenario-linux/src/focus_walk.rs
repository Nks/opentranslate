use atspi::State;
use atspi::proxy::accessible::AccessibleProxy;

use crate::exec::Session;
use crate::timeouts;
use crate::tree;
use crate::walk::AtspiWalk;

const TOP_LEVEL_ROLES: [&str; 3] = ["frame", "dialog", "window"];
const PARENT_WALK_LIMIT: u32 = 64;
const TEXT_EDITOR_ROLE: &str = "text";

struct FocusPoint {
    identity: String,
    role: String,
    name: String,
    multiline_editor: bool,
}

impl FocusPoint {
    fn describe(&self) -> String {
        format!("{} {:?}", self.role, self.name)
    }

    fn is_text_editor(&self) -> bool {
        self.role == TEXT_EDITOR_ROLE && self.multiline_editor
    }
}

#[must_use]
pub(crate) fn node_identity(node: &AccessibleProxy<'_>) -> String {
    format!(
        "{} {}",
        node.inner().destination().as_str(),
        node.inner().path()
    )
}

impl Session {
    pub(crate) async fn focus_walk_to(
        &self,
        target: &AccessibleProxy<'static>,
    ) -> Result<(), String> {
        let window = self.top_level_window(target).await?;
        let target_identity = node_identity(target);
        let mut holder = self.focused_point(&window).await?;
        if holder.is_none() {
            tree::press_key(self.tree.bus(), crate::keyboard::KEY_TAB).await?;
            holder = Some(self.await_focus_move(&window, "").await?);
        }
        let mut holder =
            holder.ok_or_else(|| "no widget reports keyboard focus in this window".to_owned())?;
        let mut visited: Vec<FocusPoint> = Vec::new();
        loop {
            if holder.identity == target_identity {
                return Ok(());
            }
            if holder.is_text_editor() {
                return Err(format!(
                    "a multiline text editor holds focus and Tab would type into it, not move focus: {}",
                    holder.describe()
                ));
            }
            let before = holder.identity.clone();
            visited.push(holder);
            tree::press_key(self.tree.bus(), crate::keyboard::KEY_TAB).await?;
            holder = self.await_focus_move(&window, &before).await?;
            if holder.identity == visited[0].identity {
                return Err(format!(
                    "Tab cycled {} focused widgets and came back to {}, the target is not keyboard reachable from this focus",
                    visited.len(),
                    holder.describe()
                ));
            }
        }
    }

    async fn await_focus_move(
        &self,
        window: &AccessibleProxy<'static>,
        before: &str,
    ) -> Result<FocusPoint, String> {
        let deadline = tokio::time::Instant::now() + timeouts::FOCUS_MOVE_TIMEOUT;
        let mut stuck: Option<FocusPoint> = None;
        loop {
            if let Some(found) = self.focused_point(window).await? {
                if found.identity != before {
                    return Ok(found);
                }
                stuck = Some(found);
            }
            if tokio::time::Instant::now() > deadline {
                return Err(match stuck {
                    Some(holder) => format!(
                        "Tab did not move focus off {}, the toolkit kept it there",
                        holder.describe()
                    ),
                    None => "no widget reports keyboard focus in this window".to_owned(),
                });
            }
            tokio::time::sleep(timeouts::POLL_INTERVAL).await;
        }
    }

    async fn focused_point(
        &self,
        window: &AccessibleProxy<'static>,
    ) -> Result<Option<FocusPoint>, String> {
        let mut walk = AtspiWalk::new(window, self.tree.bus());
        while let Some(item) = walk.next().await {
            if item.inspected.states.contains(State::Focused) {
                return Ok(Some(FocusPoint {
                    identity: node_identity(&item.proxy),
                    role: item.inspected.role,
                    name: item.inspected.name,
                    multiline_editor: item.inspected.states.contains(State::MultiLine),
                }));
            }
            walk.expand(&item);
        }
        Ok(None)
    }

    async fn top_level_window(
        &self,
        node: &AccessibleProxy<'static>,
    ) -> Result<AccessibleProxy<'static>, String> {
        let mut current = node.clone();
        for _ in 0..PARENT_WALK_LIMIT {
            let parent = tree::parent_of(&current, self.tree.bus())
                .await
                .ok_or_else(|| format!("no parent above {}", node_identity(node)))?;
            let inspected = tree::inspect(&parent).await?;
            if TOP_LEVEL_ROLES.contains(&inspected.role.as_str()) {
                return Ok(parent);
            }
            current = parent;
        }
        Err(format!(
            "no top-level window above {} within {PARENT_WALK_LIMIT} parents",
            node_identity(node)
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::FocusPoint;

    #[test]
    fn focus_point_describe_shows_role_and_quoted_name() {
        let point = FocusPoint {
            identity: ":1.4 /org/gtk/libgtk/widget/7".to_owned(),
            role: "text".to_owned(),
            name: "Source text".to_owned(),
            multiline_editor: true,
        };
        assert_eq!(point.describe(), "text \"Source text\"");
        assert!(point.is_text_editor());
    }

    #[test]
    fn focus_point_describe_keeps_an_empty_name_visible() {
        let point = FocusPoint {
            identity: String::new(),
            role: "panel".to_owned(),
            name: String::new(),
            multiline_editor: false,
        };
        assert_eq!(point.describe(), "panel \"\"");
        assert!(!point.is_text_editor());
    }

    #[test]
    fn a_single_line_field_is_not_a_text_editor() {
        let point = FocusPoint {
            identity: String::new(),
            role: "text".to_owned(),
            name: "Google Cloud project ID".to_owned(),
            multiline_editor: false,
        };
        assert!(!point.is_text_editor());
    }
}
