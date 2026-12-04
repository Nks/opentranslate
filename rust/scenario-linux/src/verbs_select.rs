use atspi::proxy::accessible::AccessibleProxy;

use crate::exec::{Session, alias_roles};
use crate::scenario::StepTarget;
use crate::timeouts;
use crate::tree;

const NAVIGATE_LIMIT: u32 = 200;

impl Session {
    pub async fn select_option(&self, target: &StepTarget, option: &str) -> Result<(), String> {
        let name = self.resolved(option);
        let outcome = self
            .retry(timeouts::STEP_TIMEOUT, || async {
                let Some(combo) = self.locate_combo(target).await? else {
                    return Ok(None);
                };
                if self.selection_committed(&combo, &name).await?
                    && self.tree.own_option_lists(&combo).await.is_empty()
                {
                    return Ok(Some(()));
                }
                self.pick_option(&combo, &name).await?;
                Ok(None)
            })
            .await;
        match outcome {
            Ok(()) => Ok(()),
            Err(reason) => Err(match self.select_evidence(target, &name).await {
                Some(note) => format!("{reason}; {note}"),
                None => reason,
            }),
        }
    }

    async fn select_evidence(&self, target: &StepTarget, wanted: &str) -> Option<String> {
        let combo = self.locate_combo(target).await.ok()??;
        let roles = alias_roles("option");
        let lists = self.tree.own_option_lists(&combo).await;
        let mut carrying = 0_usize;
        for list in &lists {
            if self.list_carries(list, &roles, wanted).await {
                carrying += 1;
            }
        }
        let expanded = self.combo_expanded(&combo).await;
        let display = self.tree.selection_text(&combo).await;
        Some(format!(
            "evidence: combo visible yes expanded={expanded} own popover lists={} carrying {wanted:?}={carrying} combo shows {display:?}",
            lists.len()
        ))
    }

    async fn locate_combo(
        &self,
        target: &StepTarget,
    ) -> Result<Option<AccessibleProxy<'static>>, String> {
        for root in self.roots().await {
            if let Some(combo) = self
                .locate_actionable(&root, &self.target_roles(target), &self.target_name(target))
                .await?
            {
                return Ok(Some(combo));
            }
        }
        Ok(None)
    }

    async fn option_list(
        &self,
        combo: &AccessibleProxy<'static>,
        roles: &[String],
        name: &str,
    ) -> Option<AccessibleProxy<'static>> {
        for list in self.tree.own_option_lists(combo).await {
            if self.list_carries(&list, roles, name).await {
                return Some(list);
            }
        }
        None
    }

    async fn combo_expanded(&self, combo: &AccessibleProxy<'static>) -> bool {
        if is_expanded(combo).await {
            return true;
        }
        match tree::parent_of(combo, self.tree.bus()).await {
            Some(parent) => is_expanded(&parent).await,
            None => false,
        }
    }

    async fn list_carries(
        &self,
        list: &AccessibleProxy<'static>,
        roles: &[String],
        name: &str,
    ) -> bool {
        for role in roles {
            if !self
                .tree
                .find_named_visible(list, role, name)
                .await
                .is_empty()
            {
                return true;
            }
        }
        false
    }

    async fn open_combo(&self, combo: &AccessibleProxy<'static>) -> Result<(), String> {
        let actions = tree::action_names(combo).await;
        if !actions.is_empty() {
            tree::press(combo).await?;
            tokio::time::sleep(timeouts::PRESS_SETTLE).await;
            return Ok(());
        }
        let inspected = tree::inspect(combo).await?;
        self.open_combo_by_keyboard(combo)
            .await
            .map_err(|walk_error| {
                format!(
                    "combo {:?} exposes no accessibility action: {walk_error}",
                    inspected.name
                )
            })
    }

    async fn open_combo_by_keyboard(&self, combo: &AccessibleProxy<'static>) -> Result<(), String> {
        self.retry(timeouts::STEP_TIMEOUT, || async {
            if !self.tree.own_option_lists(combo).await.is_empty() {
                return Ok(Some(()));
            }
            if node_has_focus(combo).await? {
                tree::press_key(self.tree.bus(), tree::KEY_ENTER).await?;
                return Ok(None);
            }
            tree::press_key(self.tree.bus(), crate::keyboard::KEY_TAB).await?;
            Ok(None)
        })
        .await
    }

    async fn pick_option(
        &self,
        combo: &AccessibleProxy<'static>,
        name: &str,
    ) -> Result<(), String> {
        let roles = alias_roles("option");
        let Some(list) = self.option_list(combo, &roles, name).await else {
            return self.open_combo(combo).await;
        };
        let Some(index) = self.option_index(&list, &roles, name).await else {
            return self.click_named(&list, &roles, name).await;
        };
        match self.navigate_to_row(&list, index).await {
            Ok(()) => {
                tree::press_key(self.tree.bus(), tree::KEY_ENTER).await?;
                tokio::time::sleep(timeouts::PRESS_SETTLE).await;
                Ok(())
            }
            Err(navigate_error) => {
                self.click_named(&list, &roles, name)
                    .await
                    .map_err(|click_error| {
                        format!("row focus failed: {navigate_error}; click failed: {click_error}")
                    })
            }
        }
    }

    async fn option_index(
        &self,
        list: &AccessibleProxy<'static>,
        roles: &[String],
        name: &str,
    ) -> Option<usize> {
        let refs = list.get_children().await.ok()?;
        for (index, object_ref) in refs.iter().enumerate() {
            let Ok(item) = tree::proxy_from_ref(object_ref, self.tree.bus()).await else {
                continue;
            };
            for role in roles {
                if !self
                    .tree
                    .find_named_visible(&item, role, name)
                    .await
                    .is_empty()
                {
                    return Some(index);
                }
            }
        }
        None
    }

    async fn navigate_to_row(
        &self,
        list: &AccessibleProxy<'static>,
        index: usize,
    ) -> Result<(), String> {
        for attempt in 0..NAVIGATE_LIMIT {
            let focused = self.focused_row_index(list).await;
            match focused {
                Some(found) if found == index => {
                    return Ok(());
                }
                Some(found) if found > index => {
                    tree::press_key(self.tree.bus(), crate::keyboard::KEY_UP).await?;
                }
                Some(_) => {
                    tree::press_key(self.tree.bus(), crate::keyboard::KEY_DOWN).await?;
                }
                None if attempt < 3 => {
                    tree::press_key(self.tree.bus(), crate::keyboard::KEY_DOWN).await?;
                }
                None => {
                    tree::press_key(self.tree.bus(), crate::keyboard::KEY_TAB).await?;
                }
            }
            tokio::time::sleep(std::time::Duration::from_millis(60)).await;
        }
        Err("could not move focus to option row".to_owned())
    }

    async fn focused_row_index(&self, list: &AccessibleProxy<'static>) -> Option<usize> {
        let refs = list.get_children().await.ok()?;
        for (index, object_ref) in refs.iter().enumerate() {
            let Ok(item) = tree::proxy_from_ref(object_ref, self.tree.bus()).await else {
                continue;
            };
            if item
                .get_state()
                .await
                .is_ok_and(|states| states.contains(atspi::State::Focused))
            {
                return Some(index);
            }
        }
        None
    }

    async fn click_named(
        &self,
        list: &AccessibleProxy<'static>,
        roles: &[String],
        name: &str,
    ) -> Result<(), String> {
        let mut last_error = String::new();
        for role in roles {
            for row in self.tree.find_named_visible(list, role, name).await {
                match tree::press(&row).await {
                    Ok(()) => {
                        tokio::time::sleep(timeouts::PRESS_SETTLE).await;
                        return Ok(());
                    }
                    Err(error) => last_error = error,
                }
            }
        }
        if last_error.is_empty() {
            return Err(format!("no visible row named {name:?} to activate"));
        }
        Err(format!(
            "no visible row named {name:?} could be activated: {last_error}"
        ))
    }

    async fn selection_committed(
        &self,
        combo: &AccessibleProxy<'static>,
        wanted: &str,
    ) -> Result<bool, String> {
        self.combo_shows(combo, wanted).await
    }
}

async fn is_expanded(node: &AccessibleProxy<'static>) -> bool {
    tree::inspect(node)
        .await
        .is_ok_and(|inspected| inspected.states.contains(atspi::State::Expanded))
}

async fn node_has_focus(node: &AccessibleProxy<'static>) -> Result<bool, String> {
    Ok(tree::inspect(node)
        .await?
        .states
        .contains(atspi::State::Focused))
}
