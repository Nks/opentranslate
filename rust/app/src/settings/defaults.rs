use crate::quick_translate::DEFAULT_QUICK_TRANSLATE_ACCELERATOR;
use crate::types::settings::{
    ActiveProviderSelection, AdvancedSettings, AppSettings, CloseBehavior, GoogleAuthMode,
    GoogleEdition, GoogleSettings, HistoryRetentionMode, LibreSettings, ProvidersFile,
    SettingsFile, ShortcutsSettings, Theme,
};
use crate::types::translation::SourceLanguageSelection;

pub(crate) const SETTINGS_FILE_NAME: &str = "settings.json";
pub(crate) const CURRENT_SCHEMA_VERSION: u32 = 1;
pub(crate) const DEFAULT_DEBOUNCE_MS: u32 = 350;
pub(crate) const MAX_DEBOUNCE_MS: u32 = 5000;
pub(crate) const DEFAULT_REQUEST_TIMEOUT_MS: u32 = 15_000;
pub(crate) const DEFAULT_LIBRE_ENDPOINT: &str = "https://libretranslate.com";
pub(crate) const DEFAULT_OPEN_MAIN_ACCELERATOR: &str = "CommandOrControl+Shift+T";
pub(crate) const TARGET_HISTORY_MAX: usize = 5;

impl Default for SettingsFile {
    fn default() -> Self {
        Self {
            schema_version: u64::from(CURRENT_SCHEMA_VERSION),
            app: AppSettings::default(),
            providers: ProvidersFile::default(),
        }
    }
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            launch_at_startup: false,
            theme: Theme::System,
            default_target_language: None,
            debounce_ms: DEFAULT_DEBOUNCE_MS,
            history_enabled: true,
            history_retention_mode: HistoryRetentionMode::Forever,
            show_tray: true,
            close_behavior: CloseBehavior::Ask,
            shortcuts: ShortcutsSettings::default(),
            advanced: AdvancedSettings::default(),
            active_provider: ActiveProviderSelection::default(),
            target_history: Vec::new(),
            unknown: serde_json::Map::new(),
        }
    }
}

impl Default for ShortcutsSettings {
    fn default() -> Self {
        Self {
            quick_translate: DEFAULT_QUICK_TRANSLATE_ACCELERATOR.to_owned(),
            open_main: DEFAULT_OPEN_MAIN_ACCELERATOR.to_owned(),
            quick_translate_enabled: true,
            unknown: serde_json::Map::new(),
        }
    }
}

impl Default for AdvancedSettings {
    fn default() -> Self {
        Self {
            request_timeout_ms: DEFAULT_REQUEST_TIMEOUT_MS,
            unknown: serde_json::Map::new(),
        }
    }
}

impl Default for ActiveProviderSelection {
    fn default() -> Self {
        Self {
            provider_id: None,
            source_selection: SourceLanguageSelection::Auto,
            target_language: None,
            unknown: serde_json::Map::new(),
        }
    }
}

impl Default for GoogleSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            auth_mode: GoogleAuthMode::ServiceAccount,
            project_id: String::new(),
            credentials_json_path: String::new(),
            api_key: None,
            edition: GoogleEdition::Basic,
            location: None,
            request_timeout_ms: DEFAULT_REQUEST_TIMEOUT_MS,
        }
    }
}

impl Default for LibreSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            endpoint: DEFAULT_LIBRE_ENDPOINT.to_owned(),
            api_key: None,
            request_timeout_ms: DEFAULT_REQUEST_TIMEOUT_MS,
            allow_self_signed_tls: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::settings::url::endpoint_url_value;
    use crate::types::settings::SettingsFile;

    #[test]
    fn default_endpoint_satisfies_the_endpoint_rule() {
        let endpoint = SettingsFile::default().providers.libretranslate.endpoint;
        assert!(endpoint_url_value(&endpoint).is_ok());
    }
}
