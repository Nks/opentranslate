//! Core-owned ports of the shared error helpers (`shared/errors/format.ts`,
//! `shared/errors/mapper.ts`, `shared/errors/http-mapper.ts`), per `CONTRACT.md` 6.3.

mod category;
mod format;
mod http;
mod mapper;
mod thrown;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use category::{ErrorCategory, format_error_category, is_known_category};
pub use format::{FormattedError, format_error_message};
pub use http::{map_http_status_to_category, truncate_provider_detail};
pub use mapper::to_error_category;
pub use thrown::Thrown;

#[cfg_attr(feature = "ffi", derive(uniffi::Record))]
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ErrorParts {
    pub name: String,
    pub message: String,
    pub app_text: String,
    pub detail: Option<String>,
}

impl ErrorParts {
    #[must_use]
    pub fn app(name: &str, message: &str) -> Self {
        Self {
            name: name.to_owned(),
            message: message.to_owned(),
            app_text: message.to_owned(),
            detail: None,
        }
    }

    #[must_use]
    pub fn with_detail(name: &str, message: &str, app_text: &str, detail: &str) -> Self {
        Self {
            name: name.to_owned(),
            message: message.to_owned(),
            app_text: app_text.to_owned(),
            detail: Some(detail.to_owned()),
        }
    }
}

#[cfg_attr(feature = "ffi", derive(uniffi::Error))]
#[derive(Error, Debug, Clone, PartialEq, Eq)]
pub enum CoreError {
    #[error("{name}: {message}", name = .0.name, message = .0.message)]
    NetworkUnavailable(ErrorParts),
    #[error("{name}: {message}", name = .0.name, message = .0.message)]
    EndpointUnreachable(ErrorParts),
    #[error("{name}: {message}", name = .0.name, message = .0.message)]
    TlsError(ErrorParts),
    #[error("{name}: {message}", name = .0.name, message = .0.message)]
    AuthenticationFailure(ErrorParts),
    #[error("{name}: {message}", name = .0.name, message = .0.message)]
    UnsupportedLanguage(ErrorParts),
    #[error("{name}: {message}", name = .0.name, message = .0.message)]
    UnsupportedDocumentType(ErrorParts),
    #[error("{name}: {message}", name = .0.name, message = .0.message)]
    QuotaExceeded(ErrorParts),
    #[error("{name}: {message}", name = .0.name, message = .0.message)]
    RateLimited(ErrorParts),
    #[error("{name}: {message}", name = .0.name, message = .0.message)]
    InvalidProviderResponse(ErrorParts),
    #[error("{name}: {message}", name = .0.name, message = .0.message)]
    InternalAppError(ErrorParts),
    #[error("{message}", message = .0.message)]
    Unknown(ErrorParts),
}

impl CoreError {
    #[must_use]
    pub fn parts(&self) -> &ErrorParts {
        match self {
            Self::NetworkUnavailable(parts)
            | Self::EndpointUnreachable(parts)
            | Self::TlsError(parts)
            | Self::AuthenticationFailure(parts)
            | Self::UnsupportedLanguage(parts)
            | Self::UnsupportedDocumentType(parts)
            | Self::QuotaExceeded(parts)
            | Self::RateLimited(parts)
            | Self::InvalidProviderResponse(parts)
            | Self::InternalAppError(parts)
            | Self::Unknown(parts) => parts,
        }
    }

    #[must_use]
    pub fn category(&self) -> ErrorCategory {
        match self {
            Self::NetworkUnavailable(_) => ErrorCategory::NetworkUnavailable,
            Self::EndpointUnreachable(_) => ErrorCategory::EndpointUnreachable,
            Self::TlsError(_) => ErrorCategory::TlsError,
            Self::AuthenticationFailure(_) => ErrorCategory::AuthenticationFailure,
            Self::UnsupportedLanguage(_) => ErrorCategory::UnsupportedLanguage,
            Self::UnsupportedDocumentType(_) => ErrorCategory::UnsupportedDocumentType,
            Self::QuotaExceeded(_) => ErrorCategory::QuotaExceeded,
            Self::RateLimited(_) => ErrorCategory::RateLimited,
            Self::InvalidProviderResponse(_) => ErrorCategory::InvalidProviderResponse,
            Self::InternalAppError(_) | Self::Unknown(_) => ErrorCategory::InternalAppError,
        }
    }

    #[must_use]
    pub fn category_id(&self) -> &'static str {
        match self {
            Self::Unknown(_) => "unknown",
            _ => self.category().as_id(),
        }
    }

    #[must_use]
    pub fn error_name(&self) -> &str {
        match self {
            Self::Unknown(parts) => parts.name.as_str(),
            _ => "AppError",
        }
    }

    #[must_use]
    pub fn rendered(&self) -> String {
        format!(
            "[{}] {}: {}",
            self.category_id(),
            self.error_name(),
            self.parts().message
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{CoreError, ErrorParts};

    fn sample_parts() -> ErrorParts {
        ErrorParts::app("AppError", "sample message")
    }

    #[test]
    fn error_parts_wire_shape_contract_253() {
        let flat = serde_json::to_string(&sample_parts()).unwrap();
        assert_eq!(
            flat,
            r#"{"name":"AppError","message":"sample message","appText":"sample message","detail":null}"#
        );
        let with_span = ErrorParts::with_detail(
            "AppError",
            "prefix \u{2014} span",
            "prefix \u{2014} ",
            "span",
        );
        let nested: serde_json::Value =
            serde_json::from_str(&serde_json::to_string(&with_span).unwrap()).unwrap();
        let keys: Vec<&str> = nested
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(keys, ["name", "message", "appText", "detail"]);
        assert_eq!(nested["name"], "AppError");
        assert_eq!(nested["message"], with_span.message);
        assert_eq!(nested["appText"], "prefix \u{2014} ");
        assert_eq!(nested["detail"], "span");
        let parsed: ErrorParts = serde_json::from_value(nested).unwrap();
        assert_eq!(parsed, with_span);
    }

    #[test]
    fn app_constructor_has_no_detail_contract_284() {
        let parts = ErrorParts::app("AppError", "no underlying span");
        assert_eq!(parts.app_text, parts.message);
        assert_eq!(parts.detail, None);
    }

    #[test]
    fn category_ids_are_verbatim_contract_300() {
        let categories = [
            (
                CoreError::NetworkUnavailable(sample_parts()),
                "network_unavailable",
            ),
            (
                CoreError::EndpointUnreachable(sample_parts()),
                "endpoint_unreachable",
            ),
            (CoreError::TlsError(sample_parts()), "tls_error"),
            (
                CoreError::AuthenticationFailure(sample_parts()),
                "authentication_failure",
            ),
            (
                CoreError::UnsupportedLanguage(sample_parts()),
                "unsupported_language",
            ),
            (
                CoreError::UnsupportedDocumentType(sample_parts()),
                "unsupported_document_type",
            ),
            (CoreError::QuotaExceeded(sample_parts()), "quota_exceeded"),
            (CoreError::RateLimited(sample_parts()), "rate_limited"),
            (
                CoreError::InvalidProviderResponse(sample_parts()),
                "invalid_provider_response",
            ),
            (
                CoreError::InternalAppError(sample_parts()),
                "internal_app_error",
            ),
            (CoreError::Unknown(sample_parts()), "unknown"),
        ];
        for (error, id) in categories {
            assert_eq!(error.category_id(), id);
        }
    }

    #[test]
    fn category_errors_display_name_and_message_contract_264() {
        let error = CoreError::RateLimited(ErrorParts::app(
            "AppError",
            "libretranslate: http 429 \u{2014} Too Many Requests",
        ));
        assert_eq!(
            error.to_string(),
            "AppError: libretranslate: http 429 \u{2014} Too Many Requests"
        );
        assert_eq!(error.error_name(), "AppError");
    }

    #[test]
    fn rendered_first_line_no_detail_span_contract_307() {
        let message = "libretranslate: http 429 \u{2014} Too Many Requests";
        let error = CoreError::RateLimited(ErrorParts::app("AppError", message));
        assert_eq!(error.parts().detail, None);
        assert_eq!(error.parts().app_text, message);
        assert_eq!(
            error.rendered(),
            format!("[rate_limited] AppError: {message}")
        );
    }

    #[test]
    fn rendered_second_line_with_detail_span_contract_308() {
        let detail = "connect ECONNREFUSED 127.0.0.1:8002";
        let app_text = "libretranslate: network error \u{2014} ";
        let message = format!("{app_text}{detail}");
        let error = CoreError::EndpointUnreachable(ErrorParts::with_detail(
            "AppError", &message, app_text, detail,
        ));
        assert_eq!(
            error.rendered(),
            format!("[endpoint_unreachable] AppError: {message}")
        );
        assert_eq!(error.parts().app_text, app_text);
        assert_eq!(error.parts().detail.as_deref(), Some(detail));
    }

    #[test]
    fn unknown_renders_with_thrown_name_ipc_storage_683_698() {
        let message = "Unexpected token < in JSON at position 0";
        let error =
            CoreError::Unknown(ErrorParts::with_detail("SyntaxError", message, "", message));
        assert_eq!(error.category_id(), "unknown");
        assert_eq!(error.error_name(), "SyntaxError");
        assert_eq!(
            error.rendered(),
            format!("[unknown] SyntaxError: {message}")
        );
        assert_eq!(error.to_string(), message);
    }

    #[test]
    fn parts_accessor_matches_variant_payload_contract_279() {
        let parts = ErrorParts::app("Error", "History store is unavailable.");
        let error = CoreError::Unknown(parts.clone());
        assert_eq!(error.parts(), &parts);
    }
}
