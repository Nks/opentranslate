pub const SETTINGS_TITLE: &str = "Settings";
pub const TAB_GENERAL: &str = "General";
pub const TAB_PROVIDERS: &str = "Providers";
pub const TAB_SHORTCUTS: &str = "Shortcuts";
pub const TAB_ADVANCED: &str = "Advanced";
pub const TAB_ABOUT: &str = "About";

pub const SHORTCUTS_PLACEHOLDER: &str = "Shortcuts settings are coming in a later build.";
pub const ADVANCED_PLACEHOLDER: &str = "Advanced settings are coming in a later build.";
pub const ABOUT_PLACEHOLDER: &str = "About information is coming in a later build.";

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

pub const BROWSE_LABEL: &str = "Browse…";
pub const NO_FILE_SELECTED: &str = "No file selected";
pub const ENTER_SECRET: &str = "Enter secret...";
pub const STORED: &str = "Stored";
pub const FILE_VALIDATION_FAILED: &str = "File validation failed.";

pub const TEST_LABEL: &str = "Test Connection";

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
