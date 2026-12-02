use super::recorder::RecorderModel;
use super::state::SettingsState;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RecorderSide {
    Hidden,
    Cancel,
    Clear,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ShortcutsSnapshot {
    pub button_text: String,
    pub side_button: RecorderSide,
    pub enabled: bool,
    pub controls_enabled: bool,
    pub read_only_note: Option<String>,
    pub save_error: Option<String>,
    pub unavailable_reason: Option<String>,
}

#[must_use]
pub fn shortcuts_snapshot(
    state: &SettingsState,
    recorder: &RecorderModel,
    unavailable_reason: Option<&str>,
) -> ShortcutsSnapshot {
    let side_button = if recorder.shows_cancel() {
        RecorderSide::Cancel
    } else if recorder.shows_clear() {
        RecorderSide::Clear
    } else {
        RecorderSide::Hidden
    };
    ShortcutsSnapshot {
        button_text: recorder.button_text(),
        side_button,
        enabled: state.app.shortcuts.quick_translate_enabled,
        controls_enabled: state.loaded,
        read_only_note: state.read_only_note.clone(),
        save_error: state.save_error.clone(),
        unavailable_reason: unavailable_reason.map(str::to_owned),
    }
}

#[cfg(test)]
#[path = "shortcuts_tests.rs"]
mod tests;
