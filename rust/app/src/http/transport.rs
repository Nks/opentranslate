use std::error::Error as StdError;
use std::io::ErrorKind;

use crate::error::ErrorCategory;

#[must_use]
pub(crate) fn category_for_error_code(code: &str) -> Option<ErrorCategory> {
    match code {
        "ENOTFOUND" | "ENETUNREACH" | "EAI_AGAIN" => Some(ErrorCategory::NetworkUnavailable),
        "ECONNREFUSED" | "ETIMEDOUT" | "ECONNRESET" | "EHOSTUNREACH" => {
            Some(ErrorCategory::EndpointUnreachable)
        }
        "CERT_HAS_EXPIRED"
        | "DEPTH_ZERO_SELF_SIGNED_CERT"
        | "SELF_SIGNED_CERT_IN_CHAIN"
        | "UNABLE_TO_VERIFY_LEAF_SIGNATURE"
        | "ERR_TLS_CERT_ALTNAME_INVALID" => Some(ErrorCategory::TlsError),
        _ => None,
    }
}

#[must_use]
pub(crate) fn category_for_http_status(status: u16) -> ErrorCategory {
    match status {
        401 | 403 => ErrorCategory::AuthenticationFailure,
        429 => ErrorCategory::RateLimited,
        402 => ErrorCategory::QuotaExceeded,
        400 => ErrorCategory::InvalidProviderResponse,
        _ => ErrorCategory::InternalAppError,
    }
}

fn code_for_io_kind(kind: ErrorKind) -> Option<&'static str> {
    match kind {
        ErrorKind::ConnectionRefused => Some("ECONNREFUSED"),
        ErrorKind::TimedOut => Some("ETIMEDOUT"),
        ErrorKind::ConnectionReset => Some("ECONNRESET"),
        ErrorKind::HostUnreachable => Some("EHOSTUNREACH"),
        _ => None,
    }
}

fn any_in_chain(
    err: &(dyn StdError + 'static),
    predicate: &dyn Fn(&(dyn StdError + 'static)) -> bool,
) -> bool {
    let mut current = Some(err);
    while let Some(cause) = current {
        if predicate(cause) {
            return true;
        }
        current = cause.source();
    }
    false
}

#[must_use]
pub(crate) fn is_certificate_error(err: &(dyn StdError + 'static)) -> bool {
    any_in_chain(err, &|cause| {
        cause
            .downcast_ref::<rustls::Error>()
            .is_some_and(is_certificate_failure)
    })
}

fn is_certificate_failure(err: &rustls::Error) -> bool {
    matches!(
        err,
        rustls::Error::InvalidCertificate(_)
            | rustls::Error::InvalidCertRevocationList(_)
            | rustls::Error::NoCertificatesPresented
    )
}

#[must_use]
pub(crate) fn category_for_error_chain(err: &(dyn StdError + 'static)) -> ErrorCategory {
    let mut current = Some(err);
    while let Some(cause) = current {
        if let Some(category) = cause
            .downcast_ref::<std::io::Error>()
            .and_then(|io_err| code_for_io_kind(io_err.kind()))
            .and_then(category_for_error_code)
        {
            return category;
        }
        if cause
            .downcast_ref::<rustls::Error>()
            .is_some_and(is_certificate_failure)
        {
            return ErrorCategory::TlsError;
        }
        current = cause.source();
    }
    ErrorCategory::InternalAppError
}

#[must_use]
pub(crate) fn send_error_category(err: &(dyn StdError + 'static)) -> ErrorCategory {
    if is_certificate_error(err) {
        return certificate_send_error_category();
    }
    ErrorCategory::EndpointUnreachable
}

fn certificate_send_error_category() -> ErrorCategory {
    ErrorCategory::EndpointUnreachable
}

#[cfg(test)]
mod tests {
    use super::{
        category_for_error_chain, category_for_error_code, category_for_http_status,
        is_certificate_error,
    };
    use crate::error::ErrorCategory;
    use std::error::Error as StdError;
    use std::fmt;
    use std::io::Error as IoError;
    use std::io::ErrorKind;

    #[derive(Debug)]
    struct Wrapped {
        inner: Box<dyn StdError + Send + Sync>,
    }

    impl fmt::Display for Wrapped {
        fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(formatter, "wrapped: {}", self.inner)
        }
    }

    impl StdError for Wrapped {
        fn source(&self) -> Option<&(dyn StdError + 'static)> {
            Some(&*self.inner)
        }
    }

    fn wrapped(inner: impl StdError + Send + Sync + 'static) -> Wrapped {
        Wrapped {
            inner: Box::new(inner),
        }
    }

    fn certificate_chain() -> Wrapped {
        wrapped(rustls::Error::InvalidCertificate(
            rustls::CertificateError::UnknownIssuer,
        ))
    }

    #[test]
    fn maps_node_dns_error_codes_to_network_unavailable_error_mapper_14() {
        for code in ["ENOTFOUND", "EAI_AGAIN", "ENETUNREACH"] {
            assert_eq!(
                category_for_error_code(code),
                Some(ErrorCategory::NetworkUnavailable)
            );
        }
    }

    #[test]
    fn maps_connection_error_codes_to_endpoint_unreachable_error_mapper_23() {
        for code in ["ECONNREFUSED", "ETIMEDOUT", "ECONNRESET", "EHOSTUNREACH"] {
            assert_eq!(
                category_for_error_code(code),
                Some(ErrorCategory::EndpointUnreachable)
            );
        }
    }

    #[test]
    fn maps_tls_error_codes_to_tls_error_error_mapper_32() {
        for code in [
            "CERT_HAS_EXPIRED",
            "DEPTH_ZERO_SELF_SIGNED_CERT",
            "SELF_SIGNED_CERT_IN_CHAIN",
            "UNABLE_TO_VERIFY_LEAF_SIGNATURE",
            "ERR_TLS_CERT_ALTNAME_INVALID",
        ] {
            assert_eq!(category_for_error_code(code), Some(ErrorCategory::TlsError));
        }
    }

    #[test]
    fn maps_401_and_403_http_statuses_to_authentication_failure_error_mapper_46() {
        for status in [401, 403] {
            assert_eq!(
                category_for_http_status(status),
                ErrorCategory::AuthenticationFailure
            );
        }
    }

    #[test]
    fn maps_429_http_status_to_rate_limited_error_mapper_55() {
        assert_eq!(category_for_http_status(429), ErrorCategory::RateLimited);
    }

    #[test]
    fn maps_402_http_status_to_quota_exceeded_error_mapper_61() {
        assert_eq!(category_for_http_status(402), ErrorCategory::QuotaExceeded);
    }

    #[test]
    fn maps_400_http_status_to_invalid_provider_response_mapper_96() {
        assert_eq!(
            category_for_http_status(400),
            ErrorCategory::InvalidProviderResponse
        );
    }

    #[test]
    fn falls_back_to_internal_app_error_for_unknown_input_error_mapper_67() {
        assert_eq!(category_for_error_code("ENO_SUCH_CODE"), None);
        assert_eq!(
            category_for_error_chain(&IoError::other("no code here")),
            ErrorCategory::InternalAppError
        );
        assert_eq!(
            category_for_http_status(500),
            ErrorCategory::InternalAppError
        );
        assert_eq!(
            category_for_http_status(404),
            ErrorCategory::InternalAppError
        );
    }

    #[test]
    fn maps_io_kinds_to_the_node_code_table_through_the_chain() {
        assert_eq!(
            category_for_error_chain(&wrapped(IoError::new(
                ErrorKind::ConnectionRefused,
                "connect refused",
            ))),
            ErrorCategory::EndpointUnreachable
        );
        assert_eq!(
            category_for_error_chain(&wrapped(IoError::new(
                ErrorKind::TimedOut,
                "connect timed out",
            ))),
            ErrorCategory::EndpointUnreachable
        );
        assert_eq!(
            category_for_error_chain(&wrapped(IoError::new(
                ErrorKind::HostUnreachable,
                "host unreachable",
            ))),
            ErrorCategory::EndpointUnreachable
        );
    }

    #[test]
    fn maps_rustls_certificate_errors_in_the_chain_to_tls_error() {
        assert!(is_certificate_error(&certificate_chain()));
        assert_eq!(
            category_for_error_chain(&certificate_chain()),
            ErrorCategory::TlsError
        );
    }

    #[test]
    fn non_certificate_rustls_errors_are_not_certificate_errors() {
        let handshake_failure = wrapped(rustls::Error::General("bad record mac".to_owned()));
        assert!(!is_certificate_error(&handshake_failure));
        assert_eq!(
            category_for_error_chain(&handshake_failure),
            ErrorCategory::InternalAppError
        );
    }
}
