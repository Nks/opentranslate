use std::time::Duration;

use reqwest::header::CONTENT_LENGTH;
use reqwest::{Response, Url};

use crate::error::{CoreError, ErrorCategory};

use super::body::{BoundedBody, read_bounded};
use super::provider::ProviderHttp;
use super::{MESSAGE_SEPARATOR, app_message_error, detail_message_error};

impl ProviderHttp {
    pub(crate) async fn download(
        &self,
        url: &str,
        max_bytes: usize,
        timeout: Option<Duration>,
    ) -> Result<Vec<u8>, CoreError> {
        if !is_same_origin(url, &self.base_url) {
            return Err(app_message_error(
                ErrorCategory::InvalidProviderResponse,
                &format!(
                    "{}: download URL is not on the configured endpoint origin",
                    self.provider_id
                ),
            ));
        }
        #[cfg(feature = "parity-harness")]
        let target_url = super::parity::route_url(url)
            .map_err(|detail| self.network_wrap(ErrorCategory::EndpointUnreachable, &detail))?;
        #[cfg(not(feature = "parity-harness"))]
        let target_url = url.to_owned();
        let builder = self
            .client
            .get(target_url.as_str())
            .header(reqwest::header::ACCEPT, "*/*");
        #[cfg(feature = "parity-harness")]
        let builder = super::parity::headers_for(url)
            .into_iter()
            .fold(builder, |builder, (name, value)| {
                builder.header(name, value)
            });
        let effective_timeout = timeout.unwrap_or(self.timeout);
        let response = self.send(builder, effective_timeout).await?;
        if !response.status().is_success() {
            return Err(self.reject_response(response).await);
        }
        if declared_too_large(&response, max_bytes) {
            return Err(self.downloaded_too_large(max_bytes));
        }
        let mut response = response;
        match read_bounded(&mut response, max_bytes).await {
            Err(err) => {
                let app_text = format!(
                    "{}: download interrupted {MESSAGE_SEPARATOR} ",
                    self.provider_id
                );
                Err(detail_message_error(
                    ErrorCategory::EndpointUnreachable,
                    &app_text,
                    &err.without_url().to_string(),
                ))
            }
            Ok(BoundedBody::TooLarge) => Err(self.downloaded_too_large(max_bytes)),
            Ok(BoundedBody::Complete(bytes)) => Ok(bytes),
        }
    }

    fn downloaded_too_large(&self, max_bytes: usize) -> CoreError {
        app_message_error(
            ErrorCategory::InvalidProviderResponse,
            &format!(
                "{}: downloaded file exceeds {max_bytes} bytes",
                self.provider_id
            ),
        )
    }
}

fn declared_too_large(response: &Response, max_bytes: usize) -> bool {
    let max = u64::try_from(max_bytes).unwrap_or(u64::MAX);
    response
        .headers()
        .get(CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .and_then(|text| text.trim().parse::<u64>().ok())
        .is_some_and(|declared| declared > max)
}

#[must_use]
pub(crate) fn is_same_origin(candidate: &str, base_url: &str) -> bool {
    let Ok(target) = Url::parse(candidate) else {
        return false;
    };
    let Ok(base) = Url::parse(base_url) else {
        return false;
    };
    let http_scheme = matches!(target.scheme(), "http" | "https");
    http_scheme && target.scheme() == base.scheme() && target.origin() == base.origin()
}

#[cfg(test)]
mod tests {
    use super::is_same_origin;

    #[test]
    fn refuses_urls_that_do_not_parse_provider_http_98() {
        assert!(!is_same_origin("not a url", "http://127.0.0.1:8080"));
        assert!(!is_same_origin("http://127.0.0.1:8080/f", ""));
    }

    #[test]
    fn refuses_protocol_mismatch_provider_http_105() {
        assert!(!is_same_origin("https://host/f", "http://host"));
        assert!(!is_same_origin("http://host/f", "https://host"));
    }

    #[test]
    fn refuses_non_http_protocols_provider_http_96() {
        assert!(!is_same_origin("file:///tmp/f", "http://host"));
        assert!(!is_same_origin("ftp://host/f", "ftp://host"));
        assert!(!is_same_origin("data:text/plain,x", "http://host"));
    }

    #[test]
    fn refuses_different_host_or_port_provider_http_108() {
        assert!(!is_same_origin("http://other:8080/f", "http://host:8080"));
        assert!(!is_same_origin(
            "http://127.0.0.1:9000/f",
            "http://127.0.0.1:8080"
        ));
    }

    #[test]
    fn accepts_same_origin_ignoring_path_and_default_port_provider_http_108() {
        assert!(is_same_origin("http://host/a/b", "http://host/c"));
        assert!(is_same_origin("http://host:80/f", "http://host"));
        assert!(is_same_origin("https://host:443/f", "https://host"));
    }
}
