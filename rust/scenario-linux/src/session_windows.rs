use atspi::State;
use atspi::proxy::accessible::AccessibleProxy;

use crate::exec::{MAIN_WINDOW_TITLE, Session, alias_roles};
use crate::scenario::StepTarget;
use crate::tree;

/// Active is the window the user last presented; the newest listed window is its fallback when none is focused.
#[must_use]
pub fn window_search_order(active_flags: &[bool]) -> Vec<usize> {
    let mut active = Vec::new();
    let mut inactive = Vec::new();
    for (index, is_active) in active_flags.iter().copied().enumerate() {
        if is_active {
            active.push(index);
        } else {
            inactive.push(index);
        }
    }
    inactive.reverse();
    active.extend(inactive);
    active
}

impl Session {
    pub fn target_roles(&self, target: &StepTarget) -> Vec<String> {
        let mapped = self.binding.resolve_target(target);
        if mapped.role != target.role || mapped.name != target.name {
            return vec![mapped.role];
        }
        alias_roles(&target.role)
    }

    pub fn target_name(&self, target: &StepTarget) -> String {
        let mapped = self.binding.resolve_target(target);
        self.resolved(&mapped.name)
    }

    pub async fn window(&self) -> Option<AccessibleProxy<'static>> {
        self.tree.find_window(MAIN_WINDOW_TITLE).await
    }

    pub async fn windows_with_active(&self) -> Vec<(AccessibleProxy<'static>, bool)> {
        let mut windows: Vec<(AccessibleProxy<'static>, bool)> = Vec::new();
        for frame in self.tree.app_windows().await {
            let active = tree::inspect(&frame)
                .await
                .is_ok_and(|node| node.states.contains(State::Active));
            windows.push((frame, active));
        }
        let flags: Vec<bool> = windows.iter().map(|(_, active)| *active).collect();
        window_search_order(&flags)
            .into_iter()
            .map(|index| windows[index].clone())
            .collect()
    }

    pub async fn roots(&self) -> Vec<AccessibleProxy<'static>> {
        self.windows_with_active()
            .await
            .into_iter()
            .map(|(frame, _)| frame)
            .collect()
    }

    pub async fn app_root(&self) -> Option<AccessibleProxy<'static>> {
        self.tree.app_proxies().await.first().cloned()
    }

    pub async fn locate(
        &self,
        root: &AccessibleProxy<'static>,
        roles: &[String],
        name: &str,
    ) -> Option<AccessibleProxy<'static>> {
        for role in roles {
            if let Some(node) = self
                .tree
                .find_named(root, role, name)
                .await
                .first()
                .cloned()
            {
                return Some(node);
            }
        }
        None
    }

    pub async fn locate_target_in_window(
        &self,
        target: &StepTarget,
    ) -> Option<(AccessibleProxy<'static>, AccessibleProxy<'static>)> {
        let roles = self.target_roles(target);
        let name = self.target_name(target);
        for root in self.roots().await {
            if let Some(node) = self.locate(&root, &roles, &name).await {
                return Some((node, root));
            }
        }
        None
    }

    pub async fn locate_target_visible(
        &self,
        target: &StepTarget,
    ) -> Option<AccessibleProxy<'static>> {
        let roles = self.target_roles(target);
        let name = self.target_name(target);
        for root in self.roots().await {
            for role in &roles {
                if let Some(node) = self
                    .tree
                    .find_named_visible(&root, role, &name)
                    .await
                    .first()
                    .cloned()
                {
                    return Some(node);
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::window_search_order;

    #[test]
    fn a_target_in_two_inactive_windows_resolves_in_the_newer_window() {
        assert_eq!(window_search_order(&[false, false]), vec![1, 0]);
        assert_eq!(window_search_order(&[false, false, false]), vec![2, 1, 0]);
    }

    #[test]
    fn an_active_window_is_searched_before_every_newer_window() {
        assert_eq!(window_search_order(&[false, true]), vec![1, 0]);
        assert_eq!(window_search_order(&[true, false, false]), vec![0, 2, 1]);
    }

    #[test]
    fn two_active_windows_keep_application_order() {
        assert_eq!(window_search_order(&[true, true]), vec![0, 1]);
        assert_eq!(window_search_order(&[]), Vec::<usize>::new());
    }
}
