use atspi::{RelationType, proxy::accessible::AccessibleProxy};

use crate::node::{path_of, proxy_from_ref};
use crate::tree::{Tree, parent_of};

impl Tree {
    pub async fn own_option_lists(
        &self,
        combo: &AccessibleProxy<'static>,
    ) -> Vec<AccessibleProxy<'static>> {
        let mut lists: Vec<AccessibleProxy<'static>> = Vec::new();
        for scope in self.popover_scopes(combo).await {
            for list in self.find_named_visible(&scope, "list", "").await {
                push_new_path(&mut lists, list);
            }
        }
        lists
    }

    async fn popover_scopes(
        &self,
        combo: &AccessibleProxy<'static>,
    ) -> Vec<AccessibleProxy<'static>> {
        let mut scopes = vec![combo.clone()];
        let mut owners = vec![combo.clone()];
        owners.extend(parent_of(combo, self.bus()).await);
        for owner in owners {
            for target in self
                .relation_targets(&owner, RelationType::ControllerFor)
                .await
            {
                push_new_path(&mut scopes, target);
            }
        }
        scopes
    }

    pub async fn relation_targets(
        &self,
        node: &AccessibleProxy<'_>,
        kind: RelationType,
    ) -> Vec<AccessibleProxy<'static>> {
        let Ok(relations) = node.get_relation_set().await else {
            return Vec::new();
        };
        let mut targets: Vec<AccessibleProxy<'static>> = Vec::new();
        for (relation, object_refs) in relations {
            if relation != kind {
                continue;
            }
            for object_ref in object_refs {
                if let Ok(proxy) = proxy_from_ref(&object_ref, self.bus()).await {
                    push_new_path(&mut targets, proxy);
                }
            }
        }
        targets
    }

    pub async fn relation_paths(
        &self,
        node: &AccessibleProxy<'_>,
        kind: RelationType,
    ) -> Vec<String> {
        self.relation_targets(node, kind)
            .await
            .iter()
            .map(|target| path_of(target))
            .collect()
    }
}

fn push_new_path(kept: &mut Vec<AccessibleProxy<'static>>, candidate: AccessibleProxy<'static>) {
    if !kept.iter().any(|seen| path_of(seen) == path_of(&candidate)) {
        kept.push(candidate);
    }
}
