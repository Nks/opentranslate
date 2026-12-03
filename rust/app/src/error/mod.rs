mod category;
mod format;
mod http;

use thiserror::Error;

pub use category::{ErrorCategory, format_error_category, is_known_category};
pub use format::{FormattedError, format_error_message};
pub use http::{map_http_status_to_category, truncate_provider_detail};

#[cfg_attr(feature = "ffi", derive(uniffi::Error))]
#[derive(Error, Debug, Clone, PartialEq, Eq)]
pub enum CoreError {
    #[error("{message}")]
    NetworkUnavailable { message: String },
    #[error("{message}")]
    EndpointUnreachable { message: String },
    #[error("{message}")]
    TlsError { message: String },
    #[error("{message}")]
    AuthenticationFailure { message: String },
    #[error("{message}")]
    UnsupportedLanguage { message: String },
    #[error("{message}")]
    UnsupportedDocumentType { message: String },
    #[error("{message}")]
    QuotaExceeded { message: String },
    #[error("{message}")]
    RateLimited { message: String },
    #[error("{message}")]
    InvalidProviderResponse { message: String },
    #[error("{message}")]
    InternalAppError { message: String },
    #[error("{message}")]
    SettingsReadOnly { message: String },
}

impl CoreError {
    #[must_use]
    pub fn new(category: ErrorCategory, message: String) -> Self {
        match category {
            ErrorCategory::NetworkUnavailable => Self::NetworkUnavailable { message },
            ErrorCategory::EndpointUnreachable => Self::EndpointUnreachable { message },
            ErrorCategory::TlsError => Self::TlsError { message },
            ErrorCategory::AuthenticationFailure => Self::AuthenticationFailure { message },
            ErrorCategory::UnsupportedLanguage => Self::UnsupportedLanguage { message },
            ErrorCategory::UnsupportedDocumentType => Self::UnsupportedDocumentType { message },
            ErrorCategory::QuotaExceeded => Self::QuotaExceeded { message },
            ErrorCategory::RateLimited => Self::RateLimited { message },
            ErrorCategory::InvalidProviderResponse => Self::InvalidProviderResponse { message },
            ErrorCategory::InternalAppError => Self::InternalAppError { message },
        }
    }

    #[must_use]
    pub fn settings_read_only(message: String) -> Self {
        Self::SettingsReadOnly { message }
    }

    #[must_use]
    pub fn message(&self) -> &str {
        match self {
            Self::NetworkUnavailable { message }
            | Self::EndpointUnreachable { message }
            | Self::TlsError { message }
            | Self::AuthenticationFailure { message }
            | Self::UnsupportedLanguage { message }
            | Self::UnsupportedDocumentType { message }
            | Self::QuotaExceeded { message }
            | Self::RateLimited { message }
            | Self::InvalidProviderResponse { message }
            | Self::InternalAppError { message }
            | Self::SettingsReadOnly { message } => message,
        }
    }

    #[must_use]
    pub fn category(&self) -> ErrorCategory {
        match self {
            Self::NetworkUnavailable { .. } => ErrorCategory::NetworkUnavailable,
            Self::EndpointUnreachable { .. } => ErrorCategory::EndpointUnreachable,
            Self::TlsError { .. } => ErrorCategory::TlsError,
            Self::AuthenticationFailure { .. } => ErrorCategory::AuthenticationFailure,
            Self::UnsupportedLanguage { .. } => ErrorCategory::UnsupportedLanguage,
            Self::UnsupportedDocumentType { .. } => ErrorCategory::UnsupportedDocumentType,
            Self::QuotaExceeded { .. } => ErrorCategory::QuotaExceeded,
            Self::RateLimited { .. } => ErrorCategory::RateLimited,
            Self::InvalidProviderResponse { .. } => ErrorCategory::InvalidProviderResponse,
            Self::InternalAppError { .. } | Self::SettingsReadOnly { .. } => {
                ErrorCategory::InternalAppError
            }
        }
    }

    #[must_use]
    pub fn category_id(&self) -> &'static str {
        self.category().as_id()
    }
}

#[cfg(test)]
mod tests {
    use super::{CoreError, ErrorCategory};

    fn sample_error(category: ErrorCategory) -> CoreError {
        CoreError::new(category, "sample message".to_owned())
    }

    #[test]
    fn every_variant_displays_and_carries_its_plain_message() {
        for category in ErrorCategory::ALL {
            let error = sample_error(category);
            assert_eq!(error.message(), "sample message");
            assert_eq!(error.to_string(), "sample message");
            assert_eq!(error.category(), category);
        }
        let read_only = CoreError::settings_read_only("settings are read only".to_owned());
        assert_eq!(read_only.message(), "settings are read only");
        assert_eq!(read_only.to_string(), "settings are read only");
        assert_eq!(read_only.category(), ErrorCategory::InternalAppError);
    }

    #[test]
    fn category_ids_are_verbatim_for_every_variant() {
        let ids = [
            (ErrorCategory::NetworkUnavailable, "network_unavailable"),
            (ErrorCategory::EndpointUnreachable, "endpoint_unreachable"),
            (ErrorCategory::TlsError, "tls_error"),
            (
                ErrorCategory::AuthenticationFailure,
                "authentication_failure",
            ),
            (ErrorCategory::UnsupportedLanguage, "unsupported_language"),
            (
                ErrorCategory::UnsupportedDocumentType,
                "unsupported_document_type",
            ),
            (ErrorCategory::QuotaExceeded, "quota_exceeded"),
            (ErrorCategory::RateLimited, "rate_limited"),
            (
                ErrorCategory::InvalidProviderResponse,
                "invalid_provider_response",
            ),
            (ErrorCategory::InternalAppError, "internal_app_error"),
        ];
        for (category, id) in ids {
            assert_eq!(sample_error(category).category_id(), id);
        }
        assert_eq!(
            CoreError::settings_read_only("blocked".to_owned()).category_id(),
            "internal_app_error"
        );
    }

    #[test]
    fn rate_limited_error_keeps_the_provider_sentence_in_its_message() {
        let error = CoreError::new(
            ErrorCategory::RateLimited,
            "libretranslate: http 429 \u{2014} Too Many Requests".to_owned(),
        );
        assert_eq!(
            error.message(),
            "libretranslate: http 429 \u{2014} Too Many Requests"
        );
    }

    #[test]
    fn every_category_builds_a_distinct_variant() {
        let errors: Vec<CoreError> = ErrorCategory::ALL
            .iter()
            .map(|category| CoreError::new(*category, "x".to_owned()))
            .collect();
        for (left_index, left) in errors.iter().enumerate() {
            for right in errors.iter().skip(left_index + 1) {
                assert_ne!(left, right);
            }
        }
        assert_ne!(
            CoreError::settings_read_only("x".to_owned()),
            CoreError::new(ErrorCategory::InternalAppError, "x".to_owned())
        );
    }
}
