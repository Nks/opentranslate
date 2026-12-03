use std::fmt;
use std::time::Duration;

use crate::types::settings::{GoogleAuthMode as FileAuthMode, GoogleSettings};

pub(crate) enum GoogleAuthMode {
    ApiKey,
    ServiceAccount { credentials_json_path: String },
}

pub(crate) struct GoogleProviderSettings {
    pub(crate) auth_mode: GoogleAuthMode,
    pub(crate) request_timeout: Duration,
}

impl fmt::Debug for GoogleAuthMode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ApiKey => formatter.debug_struct("ApiKey").finish(),
            Self::ServiceAccount {
                credentials_json_path,
            } => formatter
                .debug_struct("ServiceAccount")
                .field("credentials_json_path", credentials_json_path)
                .finish(),
        }
    }
}

impl fmt::Debug for GoogleProviderSettings {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("GoogleProviderSettings")
            .field("auth_mode", &self.auth_mode)
            .field("request_timeout", &self.request_timeout)
            .finish()
    }
}

impl GoogleProviderSettings {
    #[must_use]
    pub(crate) fn from_settings(settings: &GoogleSettings) -> Self {
        let auth_mode = match settings.auth_mode {
            FileAuthMode::ApiKey => GoogleAuthMode::ApiKey,
            FileAuthMode::ServiceAccount => GoogleAuthMode::ServiceAccount {
                credentials_json_path: settings.credentials_json_path.clone(),
            },
        };
        Self {
            auth_mode,
            request_timeout: Duration::from_millis(u64::from(settings.request_timeout_ms)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{GoogleAuthMode, GoogleProviderSettings};
    use crate::types::settings::{GoogleAuthMode as FileAuthMode, GoogleSettings};
    use std::time::Duration;

    fn api_key_slice() -> GoogleSettings {
        GoogleSettings {
            enabled: true,
            auth_mode: FileAuthMode::ApiKey,
            project_id: "demo".to_owned(),
            credentials_json_path: String::new(),
            edition: crate::types::settings::GoogleEdition::Basic,
            location: None,
            request_timeout_ms: 15_000,
        }
    }

    #[test]
    fn the_api_key_mode_carries_no_key_material_and_keeps_the_timeout() {
        let settings = GoogleProviderSettings::from_settings(&api_key_slice());
        assert!(matches!(settings.auth_mode, GoogleAuthMode::ApiKey));
        assert_eq!(settings.request_timeout, Duration::from_secs(15));
        let text = format!("{settings:?}");
        assert!(text.contains("ApiKey"), "{text}");
    }

    #[test]
    fn reads_the_validated_service_account_slice() {
        let settings = GoogleProviderSettings::from_settings(&GoogleSettings {
            enabled: true,
            auth_mode: FileAuthMode::ServiceAccount,
            project_id: "demo".to_owned(),
            credentials_json_path: "/keys/sa.json".to_owned(),
            edition: crate::types::settings::GoogleEdition::Basic,
            location: None,
            request_timeout_ms: 15_000,
        });
        match settings.auth_mode {
            GoogleAuthMode::ServiceAccount {
                ref credentials_json_path,
            } => assert_eq!(credentials_json_path, "/keys/sa.json"),
            GoogleAuthMode::ApiKey => panic!("wrong auth mode"),
        }
    }
}
