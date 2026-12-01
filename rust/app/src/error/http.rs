use super::ErrorCategory;

pub use crate::ported::errors::truncate_provider_detail;

#[must_use]
pub fn map_http_status_to_category(status: u16) -> ErrorCategory {
    match status {
        401 | 403 => ErrorCategory::AuthenticationFailure,
        402 => ErrorCategory::QuotaExceeded,
        429 => ErrorCategory::RateLimited,
        404 | 500..=599 => ErrorCategory::EndpointUnreachable,
        _ => ErrorCategory::InvalidProviderResponse,
    }
}

#[cfg(test)]
mod tests {
    use super::map_http_status_to_category;
    use crate::error::ErrorCategory;

    #[test]
    fn maps_401_and_403_to_authentication_failure_http_mapper_12() {
        assert_eq!(
            map_http_status_to_category(401),
            ErrorCategory::AuthenticationFailure
        );
        assert_eq!(
            map_http_status_to_category(403),
            ErrorCategory::AuthenticationFailure
        );
    }

    #[test]
    fn maps_402_to_quota_exceeded_http_mapper_17() {
        assert_eq!(
            map_http_status_to_category(402),
            ErrorCategory::QuotaExceeded
        );
    }

    #[test]
    fn maps_429_to_rate_limited_http_mapper_21() {
        assert_eq!(map_http_status_to_category(429), ErrorCategory::RateLimited);
    }

    #[test]
    fn maps_400_to_invalid_provider_response_by_default_http_mapper_25() {
        assert_eq!(
            map_http_status_to_category(400),
            ErrorCategory::InvalidProviderResponse
        );
    }

    #[test]
    fn maps_404_to_endpoint_unreachable_http_mapper_29() {
        assert_eq!(
            map_http_status_to_category(404),
            ErrorCategory::EndpointUnreachable
        );
    }

    #[test]
    fn maps_5xx_family_to_endpoint_unreachable_http_mapper_33() {
        for status in [500, 502, 503, 504] {
            assert_eq!(
                map_http_status_to_category(status),
                ErrorCategory::EndpointUnreachable
            );
        }
    }

    #[test]
    fn falls_back_to_invalid_provider_response_for_unexpected_status_http_mapper_40() {
        assert_eq!(
            map_http_status_to_category(418),
            ErrorCategory::InvalidProviderResponse
        );
    }
}
