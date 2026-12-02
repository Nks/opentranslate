pub const SETTINGS_TITLE: &str = "Settings";
pub const TAB_GENERAL: &str = "General";
pub const TAB_PROVIDERS: &str = "Providers";
pub const TAB_SHORTCUTS: &str = "Shortcuts";
pub const TAB_ADVANCED: &str = "Advanced";
pub const TAB_ABOUT: &str = "About";

pub const PLATFORM_LINUX: &str = "linux";

pub const SECTION_GENERAL: &str = "General";
pub const SECTION_CREDENTIALS: &str = "Credentials";
pub const SECTION_ADVANCED: &str = "Advanced";

pub const THEME_LABEL: &str = "Theme";
pub const THEME_SYSTEM: &str = "System";
pub const THEME_LIGHT: &str = "Light";
pub const THEME_DARK: &str = "Dark";

pub const DEBOUNCE_LABEL: &str = "Translation debounce (ms)";
pub const DEBOUNCE_ACCESSIBLE: &str = "Debounce milliseconds";

pub const HISTORY_LABEL: &str = "Translation history";

pub const RETENTION_LABEL: &str = "History retention";
pub const RETENTION_ACCESSIBLE: &str = "History retention mode";
pub const RETENTION_FOREVER: &str = "Keep forever";
pub const RETENTION_30_DAYS: &str = "Last 30 days";
pub const RETENTION_100_ENTRIES: &str = "Last 100 entries";

pub const TRAY_HOST_NOTE: &str = "No tray host is available on this desktop. The tray icon stays hidden until the desktop provides a StatusNotifier host.";

pub const BROWSE_LABEL: &str = "Browse…";
pub const NO_FILE_SELECTED: &str = "No file selected";
pub const ENTER_SECRET: &str = "Enter secret...";
pub const STORED: &str = "Stored";
pub const FILE_VALIDATION_FAILED: &str = "File validation failed.";

pub const TEST_LABEL: &str = "Test Connection";

pub const RECORDER_ROW_LABEL: &str = "Quick translate shortcut";
pub const RECORDER_HELP: &str = "Click the field, then press the key combination you want. The shortcut is always the same key pressed twice.";
pub const RECORDER_UNSET: &str = "Click to record";
pub const RECORDER_RECORDING: &str = "Press shortcut\u{2026} (Esc to cancel)";
pub const CANCEL_RECORDING_LABEL: &str = "Cancel";
pub const CANCEL_RECORDING_ACCESSIBLE: &str = "Cancel recording";
pub const CLEAR_LABEL: &str = "Clear";
pub const CLEAR_ACCESSIBLE: &str = "Clear shortcut";
pub const ENABLE_LABEL: &str = "Enable quick translate";
pub const RECORDER_MISSING_MODIFIER: &str =
    "Shortcut must include at least one modifier (Win, Ctrl, Alt, or Shift).";
pub const SHORTCUT_EMPTY: &str =
    "Shortcut can't be empty. Record a new shortcut or keep the current one.";

#[must_use]
pub fn chord_unavailable_session_note(session: &str) -> String {
    if session == "unknown" {
        return "Quick translate is unavailable in this session. The shortcut needs to observe keys on an X server, which is not available in this session."
            .to_owned();
    }
    format!(
        "Quick translate is unavailable in this {session} session. The shortcut needs to observe keys on an X server, which is not available in this session."
    )
}

#[must_use]
pub fn chord_unavailable_record_note() -> String {
    "Quick translate is unavailable. This X server does not support the RECORD extension, which the shortcut needs to observe keys system wide.".to_owned()
}

pub const TIMEOUT_LABEL: &str = "Request timeout (ms)";
pub const TIMEOUT_ACCESSIBLE: &str = "Request timeout";
pub const RESET_GROUP: &str = "Reset";
pub const RESET_BUTTON_LABEL: &str = "Reset Settings\u{2026}";
pub const RESET_BUTTON_ACCESSIBLE: &str = "Reset all local data";
pub const RESET_HELPER: &str =
    "Erases saved settings. Translation history and keys in the keyring are kept.";
pub const RESET_DIALOG_TITLE: &str = "Reset settings?";
pub const RESET_DIALOG_BODY: &str = "This erases the settings saved on this computer, including cached languages and the last-used provider. Translation history and keys in the keyring are not affected.";
pub const RESET_CANCEL_LABEL: &str = "Cancel";
pub const RESET_CANCEL_ACCESSIBLE: &str = "Cancel reset";
pub const RESET_CONFIRM_LABEL: &str = "Reset Settings";
pub const RESET_CONFIRM_ACCESSIBLE: &str = "Confirm reset local data";
pub const RESET_SUCCESS_TOAST: &str =
    "Settings cleared. History and keyring keys were not affected.";

pub const ABOUT_TITLE: &str = "OpenTranslate Desktop";
pub const ABOUT_TAGLINE: &str = "MIT-licensed desktop translator with a two-pane workflow.";
pub const ABOUT_BUILT_WITH: &str = "Built with Rust, GTK 4, and libadwaita.";
pub const ABOUT_LICENSE: &str = "License: MIT";

#[must_use]
pub fn about_version(version: &str) -> String {
    format!("Version {version}")
}

pub const NO_PROVIDERS: &str = "No providers registered.";
pub const VAULT_NOTE: &str =
    "The key is kept only until you quit, because no system keychain was found.";
pub const WRITE_BLOCK_PREFIX: &str = "Settings can't be saved:";
pub const SAVE_ERROR_PREFIX: &str = "Error: ";
pub const SAVED: &str = "Saved";

#[must_use]
pub fn test_connection_name(display_name: &str) -> String {
    format!("Test {display_name} connection")
}

#[must_use]
pub fn test_result_ok(language_count: usize) -> String {
    format!("OK \u{2014} {language_count} languages loaded")
}
