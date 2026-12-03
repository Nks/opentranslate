use super::state::SettingsState;

#[derive(Clone, Debug, PartialEq)]
pub struct AdvancedSnapshot {
    pub timeout: f64,
    pub controls_enabled: bool,
    pub read_only_note: Option<String>,
    pub save_error: Option<String>,
}

#[must_use]
pub fn advanced_snapshot(state: &SettingsState) -> AdvancedSnapshot {
    AdvancedSnapshot {
        timeout: f64::from(state.app.advanced.request_timeout_ms),
        controls_enabled: state.loaded,
        read_only_note: state.read_only_note.clone(),
        save_error: state.save_error.clone(),
    }
}

#[cfg(test)]
#[path = "advanced_tests.rs"]
mod tests;
