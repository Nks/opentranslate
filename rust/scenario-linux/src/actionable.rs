use atspi::State;
use atspi::StateSet;
use atspi::proxy::accessible::AccessibleProxy;

use crate::exec::Session;
use crate::scenario::StepTarget;
use crate::tree;
use crate::tree_walk::node_is_visible;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowScan {
    Ready,
    Blocked,
    NoMatch,
}

#[must_use]
pub fn scan_window(outcome: &Result<Option<AccessibleProxy<'static>>, String>) -> WindowScan {
    match outcome {
        Ok(Some(_)) => WindowScan::Ready,
        Ok(None) => WindowScan::NoMatch,
        Err(_) => WindowScan::Blocked,
    }
}

#[must_use]
pub fn first_deciding_window(scans: &[WindowScan]) -> Option<usize> {
    scans
        .iter()
        .position(|scan| !matches!(scan, WindowScan::NoMatch))
}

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
        let roles = self.target_roles(target);
        let name = self.target_name(target);
        let mut outcomes: Vec<Result<Option<AccessibleProxy<'static>>, String>> = Vec::new();
        for (frame, _) in self.windows_with_active().await {
            outcomes.push(
                self.locate_ready(&frame, &roles, &name, &ACTIVATE_STATES)
                    .await,
            );
        }
        let scans: Vec<WindowScan> = outcomes.iter().map(scan_window).collect();
        if let Some(index) = first_deciding_window(&scans) {
            if let Ok(Some(node)) = &outcomes[index] {
                return Ok(Some(node.clone()));
            }
            if let Err(error) = &outcomes[index] {
                return Err(error.clone());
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
        ACTIVATE_STATES, TYPE_STATES, WindowScan, first_deciding_window, first_visible_index,
        missing_states, row_counts_match, scan_window,
    };
    use crate::tree_walk::node_is_visible;
    use atspi::{State, StateSet};

    #[test]
    fn a_blocked_newer_window_beats_an_older_ready_window() {
        assert_eq!(
            first_deciding_window(&[WindowScan::Blocked, WindowScan::Ready]),
            Some(0)
        );
    }

    #[test]
    fn a_window_without_a_match_does_not_decide() {
        assert_eq!(
            first_deciding_window(&[WindowScan::NoMatch, WindowScan::Ready]),
            Some(1)
        );
        assert_eq!(
            first_deciding_window(&[WindowScan::NoMatch, WindowScan::Blocked, WindowScan::Ready]),
            Some(1)
        );
    }

    #[test]
    fn no_window_decides_without_a_match() {
        assert_eq!(
            first_deciding_window(&[WindowScan::NoMatch, WindowScan::NoMatch]),
            None
        );
        assert_eq!(first_deciding_window(&[]), None);
    }

    #[test]
    fn a_scan_reads_absent_and_blocked_windows() {
        assert_eq!(scan_window(&Ok(None)), WindowScan::NoMatch);
        assert_eq!(
            scan_window(&Err("target is not actionable".to_owned())),
            WindowScan::Blocked
        );
    }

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
