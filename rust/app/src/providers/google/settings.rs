use std::fmt;
use std::time::Duration;

use crate::types::settings::{GoogleAuthMode as FileAuthMode, GoogleSettings};

const REDACTED: &str = "<redacted>";

pub(crate) enum GoogleAuthMode {
    ApiKey { inline_key: String },
    ServiceAccount { credentials_json_path: String },
}

pub(crate) struct GoogleProviderSettings {
    pub(crate) auth_mode: GoogleAuthMode,
    pub(crate) request_timeout: Duration,
}

impl fmt::Debug for GoogleAuthMode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ApiKey { .. } => formatter
                .debug_struct("ApiKey")
                .field("inline_key", &REDACTED)
                .finish(),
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
            FileAuthMode::ApiKey => GoogleAuthMode::ApiKey {
                inline_key: settings.api_key.clone().unwrap_or_default(),
            },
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

    fn api_key_slice(api_key: Option<String>) -> GoogleSettings {
        GoogleSettings {
            enabled: true,
            auth_mode: FileAuthMode::ApiKey,
            project_id: "demo".to_owned(),
            credentials_json_path: String::new(),
            api_key,
            edition: crate::types::settings::GoogleEdition::Basic,
            location: None,
            request_timeout_ms: 15_000,
        }
    }

    fn inline_of(settings: &GoogleSettings) -> String {
        match GoogleProviderSettings::from_settings(settings).auth_mode {
            GoogleAuthMode::ApiKey { inline_key } => inline_key,
            GoogleAuthMode::ServiceAccount { .. } => panic!("wrong auth mode"),
        }
    }

    #[test]
    fn reads_the_validated_api_key_slice() {
        let settings =
            GoogleProviderSettings::from_settings(&api_key_slice(Some("inline-k".to_owned())));
        assert_eq!(
            inline_of(&api_key_slice(Some("inline-k".to_owned()))),
            "inline-k"
        );
        assert_eq!(settings.request_timeout, Duration::from_secs(15));
    }

    #[test]
    fn absent_api_key_is_the_empty_inline_key() {
        assert_eq!(inline_of(&api_key_slice(None)), "");
        assert_eq!(inline_of(&api_key_slice(Some(String::new()))), "");
    }

    #[test]
    fn reads_the_validated_service_account_slice() {
        let settings = GoogleProviderSettings::from_settings(&GoogleSettings {
            enabled: true,
            auth_mode: FileAuthMode::ServiceAccount,
            project_id: "demo".to_owned(),
            credentials_json_path: "/keys/sa.json".to_owned(),
            api_key: None,
            edition: crate::types::settings::GoogleEdition::Basic,
            location: None,
            request_timeout_ms: 15_000,
        });
        match settings.auth_mode {
            GoogleAuthMode::ServiceAccount {
                ref credentials_json_path,
            } => assert_eq!(credentials_json_path, "/keys/sa.json"),
            GoogleAuthMode::ApiKey { .. } => panic!("wrong auth mode"),
        }
    }

    #[test]
    fn debug_output_never_prints_the_inline_key() {
        let sentinel = "SENTINEL-INLINE-KEY-9e2c";
        let settings =
            GoogleProviderSettings::from_settings(&api_key_slice(Some(sentinel.to_owned())));
        let settings_text = format!("{settings:?}");
        let mode_text = format!("{:?}", settings.auth_mode);
        for text in [&settings_text, &mode_text] {
            assert!(!text.contains(sentinel), "{text:?} leaks the inline key");
            assert!(text.contains("<redacted>"), "{text:?} omits the redaction");
        }
    }
}
