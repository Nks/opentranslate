//! Provider HTTP kernel, ported from `electron/services/http/`
//! (`provider-http.ts`, `bounded-body.ts`, `response-body.ts`) per
//! `rust/research/ipc-translation.md` 3.0. Every provider adapter request goes
//! through here: requests, timeouts, body caps, redirect refusal, error
//! categories. Items stay unused until the provider adapters are ported.

#![allow(dead_code)]

mod body;
mod download;
#[cfg(feature = "parity-harness")]
pub(crate) mod parity;
mod provider;
mod transport;

#[cfg(test)]
mod gzip;
#[cfg(test)]
mod gzip_fixtures;
#[cfg(test)]
pub(crate) mod server;
#[cfg(test)]
pub(crate) mod server_script;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_bounds;
#[cfg(test)]
mod tests_download;
#[cfg(all(test, feature = "parity-harness"))]
mod tests_download_parity;
#[cfg(test)]
mod tests_error_mapping;
#[cfg(test)]
mod tests_key_leak;

use crate::error::{CoreError, ErrorCategory, ErrorParts};

pub(crate) use provider::{
    BoxFuture, ExecuteRequest, HttpMethod, ProviderErrorMapper, ProviderHttp, ProviderHttpConfig,
    RequestBody, document_request_timeout, strip_trailing_slash,
};

pub(crate) const MESSAGE_SEPARATOR: &str = "\u{2014}";

#[must_use]
pub(crate) fn error_from_parts(category: ErrorCategory, parts: ErrorParts) -> CoreError {
    match category {
        ErrorCategory::NetworkUnavailable => CoreError::NetworkUnavailable(parts),
        ErrorCategory::EndpointUnreachable => CoreError::EndpointUnreachable(parts),
        ErrorCategory::TlsError => CoreError::TlsError(parts),
        ErrorCategory::AuthenticationFailure => CoreError::AuthenticationFailure(parts),
        ErrorCategory::UnsupportedLanguage => CoreError::UnsupportedLanguage(parts),
        ErrorCategory::UnsupportedDocumentType => CoreError::UnsupportedDocumentType(parts),
        ErrorCategory::QuotaExceeded => CoreError::QuotaExceeded(parts),
        ErrorCategory::RateLimited => CoreError::RateLimited(parts),
        ErrorCategory::InvalidProviderResponse => CoreError::InvalidProviderResponse(parts),
        ErrorCategory::InternalAppError => CoreError::InternalAppError(parts),
    }
}

#[must_use]
pub(crate) fn app_message_error(category: ErrorCategory, message: &str) -> CoreError {
    error_from_parts(category, ErrorParts::app("AppError", message))
}

#[must_use]
pub(crate) fn detail_message_error(
    category: ErrorCategory,
    app_text: &str,
    detail: &str,
) -> CoreError {
    let message = format!("{app_text}{detail}");
    error_from_parts(
        category,
        ErrorParts::with_detail("AppError", &message, app_text, detail),
    )
}
