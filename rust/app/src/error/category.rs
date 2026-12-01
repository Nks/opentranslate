#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorCategory {
    NetworkUnavailable,
    EndpointUnreachable,
    TlsError,
    AuthenticationFailure,
    UnsupportedLanguage,
    UnsupportedDocumentType,
    QuotaExceeded,
    RateLimited,
    InvalidProviderResponse,
    InternalAppError,
}

const UNKNOWN_CATEGORY_LABEL: &str = "Unknown error";

impl ErrorCategory {
    pub const ALL: [Self; 10] = [
        Self::NetworkUnavailable,
        Self::EndpointUnreachable,
        Self::TlsError,
        Self::AuthenticationFailure,
        Self::UnsupportedLanguage,
        Self::UnsupportedDocumentType,
        Self::QuotaExceeded,
        Self::RateLimited,
        Self::InvalidProviderResponse,
        Self::InternalAppError,
    ];

    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "network_unavailable" => Some(Self::NetworkUnavailable),
            "endpoint_unreachable" => Some(Self::EndpointUnreachable),
            "tls_error" => Some(Self::TlsError),
            "authentication_failure" => Some(Self::AuthenticationFailure),
            "unsupported_language" => Some(Self::UnsupportedLanguage),
            "unsupported_document_type" => Some(Self::UnsupportedDocumentType),
            "quota_exceeded" => Some(Self::QuotaExceeded),
            "rate_limited" => Some(Self::RateLimited),
            "invalid_provider_response" => Some(Self::InvalidProviderResponse),
            "internal_app_error" => Some(Self::InternalAppError),
            _ => None,
        }
    }

    #[must_use]
    pub fn as_id(self) -> &'static str {
        match self {
            Self::NetworkUnavailable => "network_unavailable",
            Self::EndpointUnreachable => "endpoint_unreachable",
            Self::TlsError => "tls_error",
            Self::AuthenticationFailure => "authentication_failure",
            Self::UnsupportedLanguage => "unsupported_language",
            Self::UnsupportedDocumentType => "unsupported_document_type",
            Self::QuotaExceeded => "quota_exceeded",
            Self::RateLimited => "rate_limited",
            Self::InvalidProviderResponse => "invalid_provider_response",
            Self::InternalAppError => "internal_app_error",
        }
    }

    #[must_use]
    pub fn friendly_text(self) -> &'static str {
        match self {
            Self::NetworkUnavailable => "No network connection. Check your internet and try again.",
            Self::EndpointUnreachable => {
                "Could not reach the translation provider. Check the endpoint URL in Settings."
            }
            Self::TlsError => {
                "TLS certificate problem with the provider. Verify the certificate or enable \
                 self-signed TLS for this provider."
            }
            Self::AuthenticationFailure => {
                "Provider rejected the credentials. Check Settings \u{2192} Providers."
            }
            Self::UnsupportedLanguage => "The selected language is not supported by this provider.",
            Self::UnsupportedDocumentType => "This file type is not supported for translation.",
            Self::QuotaExceeded => "Translation quota exceeded for this provider.",
            Self::RateLimited => "Provider rate-limited the request. Wait a moment and retry.",
            Self::InvalidProviderResponse => "Provider returned an unexpected response.",
            Self::InternalAppError => "Something went wrong. See details for the underlying error.",
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::NetworkUnavailable => "Network unavailable",
            Self::EndpointUnreachable => "Endpoint unreachable",
            Self::TlsError => "TLS certificate error",
            Self::AuthenticationFailure => "Authentication failed",
            Self::UnsupportedLanguage => "Unsupported language",
            Self::UnsupportedDocumentType => "Unsupported document type",
            Self::QuotaExceeded => "Quota exceeded",
            Self::RateLimited => "Rate limited",
            Self::InvalidProviderResponse => "Invalid provider response",
            Self::InternalAppError => "Internal app error",
        }
    }
}

#[must_use]
pub fn is_known_category(id: &str) -> bool {
    ErrorCategory::from_id(id).is_some()
}

#[must_use]
pub fn format_error_category(id: &str) -> &'static str {
    ErrorCategory::from_id(id).map_or(UNKNOWN_CATEGORY_LABEL, ErrorCategory::label)
}

#[cfg(test)]
mod tests {
    use super::{ErrorCategory, format_error_category, is_known_category};

    #[test]
    fn is_known_category_accepts_every_defined_id_error_format_110() {
        for category in ErrorCategory::ALL {
            assert!(is_known_category(category.as_id()));
        }
    }

    #[test]
    fn is_known_category_rejects_unknown_ids_error_format_116() {
        assert!(!is_known_category("not_a_category"));
        assert!(!is_known_category(""));
        assert!(!is_known_category("unknown"));
    }

    #[test]
    fn format_error_category_labels_every_defined_id_error_format_123() {
        let labels = [
            ("network_unavailable", "Network unavailable"),
            ("endpoint_unreachable", "Endpoint unreachable"),
            ("tls_error", "TLS certificate error"),
            ("authentication_failure", "Authentication failed"),
            ("unsupported_language", "Unsupported language"),
            ("unsupported_document_type", "Unsupported document type"),
            ("quota_exceeded", "Quota exceeded"),
            ("rate_limited", "Rate limited"),
            ("invalid_provider_response", "Invalid provider response"),
            ("internal_app_error", "Internal app error"),
        ];
        for (id, label) in labels {
            assert_eq!(format_error_category(id), label);
            assert!(label.chars().count() > 3);
        }
    }

    #[test]
    fn format_error_category_labels_the_document_type_category_error_format_129() {
        assert_eq!(
            format_error_category("unsupported_document_type"),
            "Unsupported document type"
        );
    }

    #[test]
    fn format_error_category_labels_an_unknown_category_error_format_133() {
        assert_eq!(format_error_category("unknown"), "Unknown error");
    }
}
