use atspi::State;
use atspi::proxy::accessible::AccessibleProxy;

use crate::exec::{Session, alias_roles};
use crate::scenario::StepTarget;
use crate::timeouts;
use crate::tree;

async fn popover_pressed(combo: &AccessibleProxy<'static>) -> bool {
    tree::inspect(combo)
        .await
        .is_ok_and(|node| node.states.contains(State::Pressed))
}

impl Session {
    pub async fn select_option(&self, target: &StepTarget, option: &str) -> Result<(), String> {
        let roles = alias_roles("option");
        let name = self.resolved(option);
        self.retry(timeouts::STEP_TIMEOUT, || async {
            let Some(window) = self.window().await else {
                return Ok(None);
            };
            let Some(combo) = self
                .locate_actionable(
                    &window,
                    &self.target_roles(target),
                    &self.target_name(target),
                )
                .await?
            else {
                return Ok(None);
            };
            if self.selection_confirmed(&combo, &name).await {
                return Ok(Some(()));
            }
            let scope = self.popover_scope(&combo).await;
            let Some(list) = self
                .tree
                .find_named(&scope, "list", "")
                .await
                .first()
                .cloned()
            else {
                if !popover_pressed(&combo).await {
                    tree::press(&combo).await?;
                }
                return Ok(None);
            };
            let Some(option_node) = self.find_option(&list, &roles, &name).await else {
                return Ok(None);
            };
            let Some(index) = self.option_index(&list, &option_node).await else {
                return Ok(None);
            };
            self.navigate_to_row(&list, index).await?;
            tree::press_key(self.tree.bus(), tree::KEY_ENTER).await?;
            tokio::time::sleep(std::time::Duration::from_millis(150)).await;
            if self.selection_confirmed(&combo, &name).await {
                return Ok(Some(()));
            }
            Ok(None)
        })
        .await
    }

    async fn selection_confirmed(&self, combo: &AccessibleProxy<'static>, wanted: &str) -> bool {
        let displayed = self.tree.displayed_text(combo).await;
        tree::exact_text_matches(&displayed, wanted)
    }

    async fn navigate_to_row(
        &self,
        list: &AccessibleProxy<'static>,
        index: usize,
    ) -> Result<(), String> {
        for _ in 0..200_u32 {
            let focused = tree::focused_child_index(list, self.tree.bus()).await;
            match focused {
                Some(found) if found == index => {
                    return Ok(());
                }
                Some(found) if found > index => {
                    tree::press_key(self.tree.bus(), tree::KEY_UP).await?;
                }
                Some(_) => {
                    tree::press_key(self.tree.bus(), tree::KEY_DOWN).await?;
                }
                None => {
                    tree::press_key(self.tree.bus(), tree::KEY_TAB).await?;
                }
            }
            tokio::time::sleep(std::time::Duration::from_millis(80)).await;
        }
        Err("could not move focus to option row".to_owned())
    }

    async fn option_index(
        &self,
        list: &AccessibleProxy<'static>,
        option_node: &AccessibleProxy<'static>,
    ) -> Option<usize> {
        let refs = list.get_children().await.ok()?;
        for (index, object_ref) in refs.iter().enumerate() {
            if object_ref.path() == option_node.inner().path() {
                return Some(index);
            }
            let Ok(item) = tree::proxy_from_ref(object_ref, self.tree.bus()).await else {
                continue;
            };
            if tree::subtree_contains_path(&item, option_node.inner().path(), self.tree.bus()).await
            {
                return Some(index);
            }
        }
        None
    }

    async fn popover_scope(&self, combo: &AccessibleProxy<'static>) -> AccessibleProxy<'static> {
        tree::parent_of(combo, self.tree.bus())
            .await
            .unwrap_or_else(|| combo.clone())
    }

    async fn find_option(
        &self,
        combo: &AccessibleProxy<'static>,
        roles: &[String],
        name: &str,
    ) -> Option<AccessibleProxy<'static>> {
        self.locate(combo, roles, name).await
    }
}
