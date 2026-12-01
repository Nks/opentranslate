use std::sync::Arc;

use crate::deps::CoreEvents;
use crate::types::settings::{CloseBehavior, SettingsSnapshot};

pub(crate) fn emit_settings_reapply(events: &Arc<dyn CoreEvents>, snapshot: &SettingsSnapshot) {
    let shortcuts = &snapshot.app.shortcuts;
    let accelerator = shortcuts.quick_translate.clone();
    let enabled = shortcuts.quick_translate_enabled;
    events.apply_shortcuts(accelerator, enabled);
    events.apply_tray(snapshot.app.show_tray);
    let behavior = close_behavior_text(snapshot.app.close_behavior);
    events.apply_close_behavior(behavior.to_owned());
}

fn close_behavior_text(behavior: CloseBehavior) -> &'static str {
    match behavior {
        CloseBehavior::Ask => "ask",
        CloseBehavior::Hide => "hide",
        CloseBehavior::Quit => "quit",
    }
}
