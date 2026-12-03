use std::error::Error as StdError;
use std::io::Error as IoError;
use std::io::ErrorKind;

use crate::error::ErrorCategory;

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

#[must_use]
pub(crate) fn category_for_transport_error(err: &(dyn StdError + 'static)) -> ErrorCategory {
    if certificate_failure_in_chain(err) {
        return ErrorCategory::TlsError;
    }
    if let Some(category) = io_category_in_chain(err) {
        return category;
    }
    ErrorCategory::EndpointUnreachable
}

fn certificate_failure_in_chain(err: &(dyn StdError + 'static)) -> bool {
    let mut current = Some(err);
    while let Some(cause) = current {
        if is_certificate_failure(cause) {
            return true;
        }
        current = next_cause(cause);
    }
    false
}

fn io_category_in_chain(err: &(dyn StdError + 'static)) -> Option<ErrorCategory> {
    let mut current = Some(err);
    while let Some(cause) = current {
        if let Some(category) = cause
            .downcast_ref::<IoError>()
            .and_then(|io_err| category_for_io_kind(io_err.kind()))
        {
            return Some(category);
        }
        current = next_cause(cause);
    }
    None
}

fn next_cause<'a>(cause: &'a (dyn StdError + 'static)) -> Option<&'a (dyn StdError + 'static)> {
    match cause.downcast_ref::<IoError>() {
        Some(io_err) => io_err
            .get_ref()
            .map(|payload| payload as &(dyn StdError + 'static))
            .or_else(|| cause.source()),
        None => cause.source(),
    }
}

fn category_for_io_kind(kind: ErrorKind) -> Option<ErrorCategory> {
    match kind {
        ErrorKind::NetworkUnreachable | ErrorKind::NetworkDown => {
            Some(ErrorCategory::NetworkUnavailable)
        }
        ErrorKind::ConnectionRefused
        | ErrorKind::ConnectionReset
        | ErrorKind::TimedOut
        | ErrorKind::HostUnreachable => Some(ErrorCategory::EndpointUnreachable),
        _ => None,
    }
}

fn is_certificate_failure(cause: &(dyn StdError + 'static)) -> bool {
    cause
        .downcast_ref::<rustls::Error>()
        .is_some_and(is_rustls_certificate_error)
}

fn is_rustls_certificate_error(err: &rustls::Error) -> bool {
    matches!(
        err,
        rustls::Error::InvalidCertificate(_)
            | rustls::Error::InvalidCertRevocationList(_)
            | rustls::Error::NoCertificatesPresented
    )
}

#[cfg(test)]
mod tests {
    use super::{category_for_http_status, category_for_transport_error};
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

    fn certificate_failure(variant: rustls::CertificateError) -> rustls::Error {
        rustls::Error::InvalidCertificate(variant)
    }

    #[test]
    fn maps_401_and_403_http_statuses_to_authentication_failure() {
        for status in [401, 403] {
            assert_eq!(
                category_for_http_status(status),
                ErrorCategory::AuthenticationFailure
            );
        }
    }

    #[test]
    fn maps_429_http_status_to_rate_limited() {
        assert_eq!(category_for_http_status(429), ErrorCategory::RateLimited);
    }

    #[test]
    fn maps_402_http_status_to_quota_exceeded() {
        assert_eq!(category_for_http_status(402), ErrorCategory::QuotaExceeded);
    }

    #[test]
    fn maps_400_http_status_to_invalid_provider_response() {
        assert_eq!(
            category_for_http_status(400),
            ErrorCategory::InvalidProviderResponse
        );
    }

    #[test]
    fn maps_http_statuses_without_specific_meaning_to_internal_app_error() {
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
    fn maps_network_down_io_error_kind_to_network_unavailable() {
        assert_eq!(
            category_for_transport_error(&IoError::new(ErrorKind::NetworkDown, "network down")),
            ErrorCategory::NetworkUnavailable
        );
    }

    #[test]
    fn maps_network_unreachable_io_error_kind_to_network_unavailable() {
        assert_eq!(
            category_for_transport_error(&IoError::new(
                ErrorKind::NetworkUnreachable,
                "network unreachable",
            )),
            ErrorCategory::NetworkUnavailable
        );
    }

    #[test]
    fn maps_network_down_io_error_kind_deep_in_the_chain_to_network_unavailable() {
        assert_eq!(
            category_for_transport_error(&wrapped(IoError::new(
                ErrorKind::NetworkDown,
                "network down",
            ))),
            ErrorCategory::NetworkUnavailable
        );
    }

    #[test]
    fn maps_connection_refused_reset_timeout_and_host_unreachable_to_endpoint_unreachable() {
        for kind in [
            ErrorKind::ConnectionRefused,
            ErrorKind::ConnectionReset,
            ErrorKind::TimedOut,
            ErrorKind::HostUnreachable,
        ] {
            assert_eq!(
                category_for_transport_error(&wrapped(IoError::new(kind, "connect failure"))),
                ErrorCategory::EndpointUnreachable
            );
        }
    }

    #[test]
    fn maps_rustls_certificate_errors_to_tls_error() {
        for error in [
            certificate_failure(rustls::CertificateError::UnknownIssuer),
            certificate_failure(rustls::CertificateError::Expired),
            certificate_failure(rustls::CertificateError::NotValidForName),
            rustls::Error::NoCertificatesPresented,
        ] {
            assert_eq!(
                category_for_transport_error(&wrapped(error)),
                ErrorCategory::TlsError
            );
        }
    }

    #[test]
    fn maps_certificate_failure_beneath_an_unmatched_io_error_to_tls_error() {
        let io_wrapping_certificate = IoError::new(
            ErrorKind::InvalidData,
            certificate_failure(rustls::CertificateError::UnknownIssuer),
        );
        assert_eq!(
            category_for_transport_error(&wrapped(io_wrapping_certificate)),
            ErrorCategory::TlsError
        );
    }

    #[test]
    fn maps_non_certificate_rustls_errors_to_endpoint_unreachable() {
        assert_eq!(
            category_for_transport_error(&wrapped(rustls::Error::General(
                "bad record mac".to_owned(),
            ))),
            ErrorCategory::EndpointUnreachable
        );
    }

    #[test]
    fn maps_unrecognized_transport_failures_to_endpoint_unreachable() {
        assert_eq!(
            category_for_transport_error(&IoError::other("no known cause")),
            ErrorCategory::EndpointUnreachable
        );
    }

    #[test]
    fn name_resolution_failure_text_alone_is_endpoint_unreachable() {
        assert_eq!(
            category_for_transport_error(&IoError::other(
                "failed to lookup address information: Name or service not known",
            )),
            ErrorCategory::EndpointUnreachable
        );
    }
}
