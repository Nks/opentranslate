use super::{ErrorCategory, Thrown};

/// Maps the inputs the core can throw. The shipped `code` and `status` property
/// branches of `mapper.ts` belong to Node and provider objects and are not ported.
#[must_use]
pub fn to_error_category(err: Thrown<'_>) -> ErrorCategory {
    match err {
        Thrown::Core(error) => error.category(),
        Thrown::Std(_) | Thrown::Text(_) => ErrorCategory::InternalAppError,
    }
}

#[cfg(test)]
mod tests {
    use super::to_error_category;
    use crate::error::{CoreError, ErrorCategory, ErrorParts, Thrown};
    use std::io::Error as IoError;

    fn sample_parts() -> ErrorParts {
        ErrorParts::app("AppError", "boom")
    }

    #[test]
    fn to_error_category_returns_the_core_error_category_error_mapper_9() {
        let cases = [
            (
                CoreError::NetworkUnavailable(sample_parts()),
                ErrorCategory::NetworkUnavailable,
            ),
            (
                CoreError::EndpointUnreachable(sample_parts()),
                ErrorCategory::EndpointUnreachable,
            ),
            (CoreError::TlsError(sample_parts()), ErrorCategory::TlsError),
            (
                CoreError::AuthenticationFailure(sample_parts()),
                ErrorCategory::AuthenticationFailure,
            ),
            (
                CoreError::UnsupportedLanguage(sample_parts()),
                ErrorCategory::UnsupportedLanguage,
            ),
            (
                CoreError::UnsupportedDocumentType(sample_parts()),
                ErrorCategory::UnsupportedDocumentType,
            ),
            (
                CoreError::QuotaExceeded(sample_parts()),
                ErrorCategory::QuotaExceeded,
            ),
            (
                CoreError::RateLimited(sample_parts()),
                ErrorCategory::RateLimited,
            ),
            (
                CoreError::InvalidProviderResponse(sample_parts()),
                ErrorCategory::InvalidProviderResponse,
            ),
            (
                CoreError::InternalAppError(sample_parts()),
                ErrorCategory::InternalAppError,
            ),
        ];
        for (error, category) in cases {
            assert_eq!(to_error_category(Thrown::Core(&error)), category);
        }
    }

    #[test]
    fn to_error_category_falls_back_to_internal_app_error_error_mapper_67() {
        let unclassified = CoreError::Unknown(ErrorParts::app("Error", "unknown"));
        assert_eq!(
            to_error_category(Thrown::Core(&unclassified)),
            ErrorCategory::InternalAppError
        );
        assert_eq!(
            to_error_category(Thrown::Std(&IoError::other("unknown"))),
            ErrorCategory::InternalAppError
        );
        assert_eq!(
            to_error_category(Thrown::Text("random string")),
            ErrorCategory::InternalAppError
        );
    }
}
