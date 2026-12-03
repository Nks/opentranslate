use super::ErrorCategory;

const MAX_PROVIDER_DETAIL_CHARS: usize = 200;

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

#[must_use]
pub fn truncate_provider_detail(detail: &str) -> String {
    if detail.chars().take(MAX_PROVIDER_DETAIL_CHARS + 1).count() <= MAX_PROVIDER_DETAIL_CHARS {
        return detail.to_owned();
    }
    let head: String = detail.chars().take(MAX_PROVIDER_DETAIL_CHARS).collect();
    format!("{head}\u{2026}")
}

#[cfg(test)]
mod tests {
    use super::{map_http_status_to_category, truncate_provider_detail};
    use crate::error::ErrorCategory;

    fn truncated(detail: &str) -> String {
        truncate_provider_detail(detail)
    }

    #[test]
    fn maps_401_and_403_to_authentication_failure() {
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
    fn maps_402_to_quota_exceeded() {
        assert_eq!(
            map_http_status_to_category(402),
            ErrorCategory::QuotaExceeded
        );
    }

    #[test]
    fn maps_429_to_rate_limited() {
        assert_eq!(map_http_status_to_category(429), ErrorCategory::RateLimited);
    }

    #[test]
    fn maps_400_to_invalid_provider_response_by_default() {
        assert_eq!(
            map_http_status_to_category(400),
            ErrorCategory::InvalidProviderResponse
        );
    }

    #[test]
    fn maps_404_to_endpoint_unreachable() {
        assert_eq!(
            map_http_status_to_category(404),
            ErrorCategory::EndpointUnreachable
        );
    }

    #[test]
    fn maps_5xx_family_to_endpoint_unreachable() {
        for status in [500, 502, 503, 504] {
            assert_eq!(
                map_http_status_to_category(status),
                ErrorCategory::EndpointUnreachable
            );
        }
    }

    #[test]
    fn falls_back_to_invalid_provider_response_for_unexpected_status() {
        assert_eq!(
            map_http_status_to_category(418),
            ErrorCategory::InvalidProviderResponse
        );
    }

    #[test]
    fn keeps_details_within_the_char_limit_untouched() {
        assert_eq!(truncated(""), "");
        assert_eq!(truncated("short detail"), "short detail");
        let exact = "a".repeat(200);
        assert_eq!(truncated(&exact), exact);
        let exact_with_astral = format!("{}\u{1F600}", "a".repeat(199));
        assert_eq!(truncated(&exact_with_astral), exact_with_astral);
    }

    #[test]
    fn cuts_at_200_chars_and_appends_the_ellipsis() {
        let long = "a".repeat(201);
        assert_eq!(truncated(&long), format!("{}\u{2026}", "a".repeat(200)));
        let over_limit = format!("{}\u{1F600}", "a".repeat(200));
        assert_eq!(
            truncated(&over_limit),
            format!("{}\u{2026}", "a".repeat(200))
        );
        assert_eq!(truncated(&over_limit).chars().count(), 201);
    }
}
