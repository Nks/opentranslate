use atspi::State;
use atspi::proxy::accessible::AccessibleProxy;

use crate::exec::{MAIN_WINDOW_TITLE, Session, alias_roles};
use crate::scenario::StepTarget;
use crate::tree;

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

    pub async fn roots(&self) -> Vec<AccessibleProxy<'static>> {
        let mut active = Vec::new();
        let mut rest = Vec::new();
        for frame in self.tree.app_windows().await {
            if tree::inspect(&frame)
                .await
                .is_ok_and(|node| node.states.contains(State::Active))
            {
                active.push(frame);
            } else {
                rest.push(frame);
            }
        }
        active.extend(rest);
        active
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

    pub async fn locate_target(&self, target: &StepTarget) -> Option<AccessibleProxy<'static>> {
        let roles = self.target_roles(target);
        let name = self.target_name(target);
        for root in self.roots().await {
            if let Some(node) = self.locate(&root, &roles, &name).await {
                return Some(node);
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
