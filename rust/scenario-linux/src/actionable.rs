use atspi::State;
use atspi::StateSet;
use atspi::proxy::accessible::AccessibleProxy;

use crate::exec::Session;
use crate::scenario::StepTarget;
use crate::tree;
use crate::tree_walk::node_is_visible;

const ACTIVATE_STATES: [State; 1] = [State::Sensitive];
const TYPE_STATES: [State; 2] = [State::Sensitive, State::Editable];

#[must_use]
pub fn first_visible_index(states: &[StateSet]) -> Option<usize> {
    states.iter().position(|set| node_is_visible(*set))
}

#[must_use]
pub fn missing_states(states: StateSet, required: &[State]) -> Vec<&'static str> {
    required
        .iter()
        .filter(|state| !states.contains(**state))
        .map(State::to_static_str)
        .collect()
}

#[must_use]
pub fn row_counts_match(found: usize, expected: u64) -> bool {
    found == usize::try_from(expected).unwrap_or(usize::MAX)
}

impl Session {
    pub async fn locate_actionable(
        &self,
        root: &AccessibleProxy<'static>,
        roles: &[String],
        name: &str,
    ) -> Result<Option<AccessibleProxy<'static>>, String> {
        self.locate_ready(root, roles, name, &ACTIVATE_STATES).await
    }

    pub async fn locate_target_actionable(
        &self,
        target: &StepTarget,
    ) -> Result<Option<AccessibleProxy<'static>>, String> {
        for root in self.roots().await {
            if let Some(node) = self
                .locate_ready(
                    &root,
                    &self.target_roles(target),
                    &self.target_name(target),
                    &ACTIVATE_STATES,
                )
                .await?
            {
                return Ok(Some(node));
            }
        }
        Ok(None)
    }

    pub async fn locate_target_typeable(
        &self,
        target: &StepTarget,
    ) -> Result<Option<AccessibleProxy<'static>>, String> {
        for root in self.roots().await {
            if let Some(node) = self
                .locate_ready(
                    &root,
                    &self.target_roles(target),
                    &self.target_name(target),
                    &TYPE_STATES,
                )
                .await?
            {
                return Ok(Some(node));
            }
        }
        Ok(None)
    }

    async fn locate_ready(
        &self,
        root: &AccessibleProxy<'static>,
        roles: &[String],
        name: &str,
        required: &[State],
    ) -> Result<Option<AccessibleProxy<'static>>, String> {
        for role in roles {
            let matches = self.tree.find_named(root, role, name).await;
            let mut states = Vec::with_capacity(matches.len());
            for node in &matches {
                let inspected = tree::inspect(node).await?;
                states.push(inspected.states);
            }
            let Some(index) = first_visible_index(&states) else {
                continue;
            };
            let missing = missing_states(states[index], required);
            if !missing.is_empty() {
                return Err(format!(
                    "target {name:?} is not actionable, missing states: {}",
                    missing.join(", ")
                ));
            }
            return Ok(Some(matches[index].clone()));
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ACTIVATE_STATES, TYPE_STATES, first_visible_index, missing_states, row_counts_match,
    };
    use crate::tree_walk::node_is_visible;
    use atspi::{State, StateSet};

    fn states_with(states: &[State]) -> StateSet {
        let mut set = StateSet::default();
        for state in states {
            set.insert(*state);
        }
        set
    }

    #[test]
    fn hidden_matches_are_skipped_before_choice() {
        let hidden = states_with(&[State::Visible, State::Sensitive]);
        let shown = states_with(&[State::Showing, State::Visible, State::Sensitive]);
        assert_eq!(first_visible_index(&[hidden]), None);
        assert_eq!(first_visible_index(&[hidden, shown]), Some(1));
    }

    #[test]
    fn disabled_first_visible_match_blocks_later_enabled_match() {
        let blocked = states_with(&[State::Showing, State::Visible]);
        let ready = states_with(&[State::Showing, State::Visible, State::Sensitive]);
        let index = first_visible_index(&[blocked, ready]).expect("a visible match exists");
        assert_eq!(index, 0);
        assert_eq!(missing_states(blocked, &ACTIVATE_STATES), ["sensitive"]);
    }

    #[test]
    fn visible_sensitive_match_is_ready() {
        let ready = states_with(&[State::Showing, State::Visible, State::Sensitive]);
        let index = first_visible_index(&[ready]).expect("a visible match exists");
        assert_eq!(index, 0);
        assert_eq!(missing_states(ready, &ACTIVATE_STATES), [] as [&str; 0]);
    }

    #[test]
    fn read_only_field_blocks_type_and_names_editable() {
        let read_only = states_with(&[State::Showing, State::Visible, State::Sensitive]);
        assert_eq!(missing_states(read_only, &TYPE_STATES), ["editable"]);
    }

    #[test]
    fn editable_field_passes_type_gate() {
        let editable = states_with(&[
            State::Showing,
            State::Visible,
            State::Sensitive,
            State::Editable,
        ]);
        assert_eq!(missing_states(editable, &TYPE_STATES), [] as [&str; 0]);
    }

    #[test]
    fn row_count_matches_expected_total() {
        assert!(row_counts_match(2, 2));
        assert!(row_counts_match(0, 0));
        assert!(!row_counts_match(3, 2));
        assert!(!row_counts_match(2, 3));
        assert!(row_counts_match(usize::MAX, u64::MAX));
    }

    #[test]
    fn row_counting_requires_showing_and_visible_only() {
        assert!(node_is_visible(states_with(&[
            State::Showing,
            State::Visible,
            State::Sensitive
        ])));
        assert!(node_is_visible(states_with(&[
            State::Showing,
            State::Visible
        ])));
        assert!(!node_is_visible(states_with(&[
            State::Visible,
            State::Sensitive
        ])));
        assert!(!node_is_visible(states_with(&[State::Showing])));
    }
}
