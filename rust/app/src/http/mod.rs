#![allow(dead_code)]

mod body;
mod download;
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
#[cfg(test)]
mod tests_error_mapping;
#[cfg(test)]
mod tests_key_leak;

use crate::error::{CoreError, ErrorCategory};

pub(crate) use provider::{
    BoxFuture, ExecuteRequest, HttpMethod, ProviderErrorMapper, ProviderHttp, ProviderHttpConfig,
    RequestBody, document_request_timeout, strip_trailing_slash,
};

pub(crate) const MESSAGE_SEPARATOR: &str = "\u{2014}";

#[must_use]
pub(crate) fn app_message_error(category: ErrorCategory, message: &str) -> CoreError {
    CoreError::new(category, message.to_owned())
}

#[must_use]
pub(crate) fn detail_message_error(
    category: ErrorCategory,
    app_text: &str,
    detail: &str,
) -> CoreError {
    CoreError::new(category, format!("{app_text}{detail}"))
}
