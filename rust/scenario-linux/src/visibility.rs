use std::time::Duration;

use atspi::CoordType;
use atspi::proxy::accessible::AccessibleProxy;
use atspi::{State, StateSet};

use crate::node::{Node, component_extents};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VisibilityRule {
    StateBelowFrame,
    ExtentsBelowFrame,
}

#[derive(Clone, Copy)]
pub struct VisibilitySample {
    pub is_frame: bool,
    pub showing: bool,
}

pub const VISIBILITY_MIN_SAMPLED_NODES: usize = 24;
pub const VISIBILITY_SCAN_NODE_LIMIT: usize = 120;
pub const VISIBILITY_CLASSIFY_TIMEOUT: Duration = Duration::from_secs(15);

#[must_use]
pub fn showing_rule_visible(states: StateSet) -> bool {
    states.contains(State::Showing) && states.contains(State::Visible)
}

#[must_use]
pub fn extents_rule_visible(role: &str, states: StateSet, width: i32, height: i32) -> bool {
    if role == "frame" {
        return true;
    }
    states.contains(State::Visible) && width > 0 && height > 0
}

pub async fn rule_node_is_visible(
    rule: VisibilityRule,
    inspected: &Node,
    proxy: &AccessibleProxy<'static>,
) -> Result<bool, String> {
    match rule {
        VisibilityRule::StateBelowFrame => Ok(showing_rule_visible(inspected.states)),
        VisibilityRule::ExtentsBelowFrame => {
            let (width, height) = if inspected.role == "frame" {
                (1, 1)
            } else if inspected.states.contains(State::Visible) {
                let extents = component_extents(proxy, CoordType::Window).await?;
                (extents.2, extents.3)
            } else {
                (0, 0)
            };
            Ok(extents_rule_visible(
                &inspected.role,
                inspected.states,
                width,
                height,
            ))
        }
    }
}

#[must_use]
pub fn classify_visibility(samples: &[VisibilitySample]) -> Option<VisibilityRule> {
    let showing_frames = samples
        .iter()
        .filter(|sample| sample.is_frame && sample.showing)
        .count();
    let showing_below_frame = samples
        .iter()
        .filter(|sample| !sample.is_frame && sample.showing)
        .count();
    if showing_below_frame > 0 {
        return Some(VisibilityRule::StateBelowFrame);
    }
    if showing_frames > 0 && samples.len() >= VISIBILITY_MIN_SAMPLED_NODES {
        return Some(VisibilityRule::ExtentsBelowFrame);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{
        VisibilityRule, VisibilitySample, classify_visibility, extents_rule_visible,
        showing_rule_visible,
    };
    use atspi::{State, StateSet};

    fn states_with(states: &[State]) -> StateSet {
        let mut set = StateSet::default();
        for state in states {
            set.insert(*state);
        }
        set
    }

    fn sample(is_frame: bool, showing: bool) -> VisibilitySample {
        VisibilitySample { is_frame, showing }
    }

    fn tree(showing_frames: usize, showing_below: usize, other: usize) -> Vec<VisibilitySample> {
        let mut samples = Vec::new();
        samples.extend((0..showing_frames).map(|_| sample(true, true)));
        samples.extend((0..showing_below).map(|_| sample(false, true)));
        samples.extend((0..other).map(|_| sample(false, false)));
        samples
    }

    #[test]
    fn a_4_14_style_tree_with_showing_descendants_keeps_the_state_rule() {
        let samples = tree(1, 30, 10);
        assert_eq!(
            classify_visibility(&samples),
            Some(VisibilityRule::StateBelowFrame)
        );
    }

    #[test]
    fn a_4_6_style_tree_showing_only_on_the_frame_switches_to_extents() {
        let samples = tree(1, 0, 40);
        assert_eq!(
            classify_visibility(&samples),
            Some(VisibilityRule::ExtentsBelowFrame)
        );
    }

    #[test]
    fn a_hidden_4_14_window_without_any_showing_node_stays_undecided() {
        let samples = tree(0, 0, 40);
        assert_eq!(classify_visibility(&samples), None);
    }

    #[test]
    fn too_few_sampled_nodes_stay_undecided() {
        let samples = tree(1, 0, 2);
        assert_eq!(classify_visibility(&samples), None);
    }

    #[test]
    fn a_second_showing_frame_alone_does_not_decide() {
        let samples = tree(2, 0, 0);
        assert_eq!(classify_visibility(&samples), None);
    }

    #[test]
    fn the_state_rule_needs_showing_and_visible() {
        assert!(showing_rule_visible(states_with(&[
            State::Showing,
            State::Visible
        ])));
        assert!(!showing_rule_visible(states_with(&[State::Visible])));
        assert!(!showing_rule_visible(states_with(&[State::Showing])));
        assert!(!showing_rule_visible(states_with(&[State::Sensitive])));
    }

    #[test]
    fn the_extents_rule_keeps_frames_and_needs_visible_positive_area() {
        assert!(extents_rule_visible("frame", states_with(&[]), 0, 0));
        assert!(extents_rule_visible(
            "push button",
            states_with(&[State::Visible]),
            80,
            24
        ));
        assert!(!extents_rule_visible(
            "push button",
            states_with(&[State::Visible]),
            0,
            0
        ));
        assert!(!extents_rule_visible(
            "push button",
            states_with(&[State::Showing]),
            80,
            24
        ));
    }
}
