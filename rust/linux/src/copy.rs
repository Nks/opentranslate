pub const WINDOW_TITLE: &str = "OpenTranslate Desktop";
pub const PROVIDER_LABEL: &str = "Translation provider";
pub const PROVIDER_PLACEHOLDER: &str = "Select provider";
pub const SOURCE_LABEL: &str = "Source language";
pub const TARGET_LABEL: &str = "Target language";
pub const SWAP_LABEL: &str = "Swap languages";
pub const AUTO_DETECT_LABEL: &str = "Auto Detect";
pub const TARGET_PLACEHOLDER: &str = "Select language";
pub const NO_LANGUAGES_PLACEHOLDER: &str = "Provider has no languages";
pub const NO_LANGUAGES_REASON: &str =
    "Active provider returned no languages \u{2014} pick another provider in Settings";
pub const SEARCH_PLACEHOLDER: &str = "Search languages...";
pub const SOURCE_TEXT_LABEL: &str = "Source text";
pub const SOURCE_PLACEHOLDER: &str = "Type or paste text here...";
pub const PANE_DISABLED_PLACEHOLDER: &str = "Configure a provider to translate";
pub const CLEAR_LABEL: &str = "Clear";
pub const CLEAR_ACCESSIBLE: &str = "Clear input";
pub const OUTPUT_TEXT_LABEL: &str = "Translated text";
pub const COPY_LABEL: &str = "Copy";
pub const COPIED_LABEL: &str = "Copied";
pub const COPY_TRANSLATION_LABEL: &str = "Copy translation";
pub const COPIED_TRANSLATION_ACCESSIBLE: &str = "Translation copied";
pub const EMPTY_HEADING: &str = "Configure a provider to start translating";
pub const EMPTY_BODY: &str = "OpenTranslate Desktop needs a configured translation provider before it can translate text. Open Settings to enable Google Cloud Translation or LibreTranslate.";
pub const OPEN_SETTINGS_LABEL: &str = "Open Settings";
pub const OPEN_SETTINGS_ACCESSIBLE: &str = "Open provider settings";
pub const DISMISS_LABEL: &str = "Dismiss";
pub const DISMISS_ACCESSIBLE: &str = "Dismiss error";
pub const SHOW_DETAILS_LABEL: &str = "Show details";
pub const HIDE_DETAILS_LABEL: &str = "Hide details";
pub const SHOW_DETAILS_ACCESSIBLE: &str = "Show error details";
pub const HIDE_DETAILS_ACCESSIBLE: &str = "Hide error details";
pub const RETRY_LABEL: &str = "Retry";
pub const RETRY_ACCESSIBLE: &str = "Retry translation";
pub const NAV_HISTORY_LABEL: &str = "History";
pub const NAV_HISTORY_ACCESSIBLE: &str = "History";
pub const NAV_DOCUMENTS_LABEL: &str = "Documents";
pub const NAV_DOCUMENTS_ACCESSIBLE: &str = "Documents";
pub const NAV_SETTINGS_LABEL: &str = "Settings";
pub const NAV_SETTINGS_ACCESSIBLE: &str = "Settings";
pub const READY_LABEL: &str = "Ready";
pub const FULL_ERROR_DETAIL_LABEL: &str = "Full error detail";
pub const COPY_ERROR_DETAIL_ACCESSIBLE: &str = "Copy error detail";
pub const CLOSE_TITLE: &str = "Hide to tray or quit?";
pub const CLOSE_BODY: &str = "OpenTranslate keeps a system-tray icon for quick access. Closing the window can either keep the app running in the tray or quit entirely.";
pub const CLOSE_REMEMBER: &str = "Remember this choice";
pub const CLOSE_HIDE_LABEL: &str = "Hide to tray";
pub const CLOSE_QUIT_LABEL: &str = "Quit";
pub const CLOSE_HIDE_ACCESSIBLE: &str = "Hide window to tray";
pub const CLOSE_QUIT_ACCESSIBLE: &str = "Quit OpenTranslate";
pub const QT_NOT_APPLIED_TITLE: &str = "Quick Translate shortcut not applied";
pub const QT_NOT_APPLIED_MESSAGE: &str = "The new quick-translate shortcut could not be registered";
pub const QT_UNAVAILABLE_TITLE: &str = "Quick Translate unavailable";
pub const QT_UNAVAILABLE_MESSAGE: &str = "Quick translate shortcut could not be registered";
pub const QT_UNAVAILABLE_DETAIL: &str = "Could not start the global key observer. The quick-translate shortcut will be unavailable until the app is restarted.";
pub const QT_NO_PREVIOUS_SHORTCUT: &str = "(none)";
pub const DIALOG_OK_LABEL: &str = "OK";

#[must_use]
pub fn characters_label(count: usize) -> String {
    format!("{count} characters")
}

#[must_use]
pub fn qt_not_applied_detail(previous: &str, reason: &str) -> String {
    format!("The previous shortcut \"{previous}\" remains active.\n\nDetails: {reason}")
}
