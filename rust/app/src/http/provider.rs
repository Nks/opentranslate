use std::fmt::Write as _;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use reqwest::Response;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use serde_json::Value;

use crate::error::{CoreError, ErrorCategory};

use super::body::{read_error_body, read_json_body};
use super::transport::send_error_category;
use super::{MESSAGE_SEPARATOR, app_message_error, detail_message_error};

pub(crate) type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

pub(crate) trait AuthHeaders: Send + Sync {
    fn request_headers(&self) -> BoxFuture<'_, Result<Vec<(String, String)>, CoreError>>;
}

pub(crate) trait ProviderErrorMapper: Send + Sync {
    fn map_error(&self, status: u16, body: Option<Value>) -> CoreError;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum HttpMethod {
    Get,
    Post,
}

pub(crate) enum RequestBody {
    Form(Vec<(String, String)>),
    Multipart(reqwest::multipart::Form),
}

pub(crate) struct ExecuteRequest<'a> {
    pub(crate) method: HttpMethod,
    pub(crate) path: &'a str,
    pub(crate) body: Option<RequestBody>,
    pub(crate) extra_headers: Vec<(String, String)>,
    pub(crate) accept: Option<&'a str>,
    pub(crate) timeout: Option<Duration>,
}

pub(crate) struct ProviderHttpConfig {
    pub(crate) provider_id: String,
    pub(crate) base_url: String,
    pub(crate) timeout: Duration,
    pub(crate) accept_invalid_certificates: bool,
    pub(crate) auth: Option<Arc<dyn AuthHeaders>>,
    pub(crate) error_mapper: Arc<dyn ProviderErrorMapper>,
}

pub(crate) struct ProviderHttp {
    pub(super) provider_id: String,
    pub(super) base_url: String,
    pub(super) client: reqwest::Client,
    pub(super) timeout: Duration,
    pub(super) auth: Option<Arc<dyn AuthHeaders>>,
    pub(super) error_mapper: Arc<dyn ProviderErrorMapper>,
}

pub(crate) const DOCUMENT_REQUEST_TIMEOUT: Duration = Duration::from_secs(300);

#[must_use]
pub(crate) fn document_request_timeout(request_timeout: Duration) -> Duration {
    request_timeout.max(DOCUMENT_REQUEST_TIMEOUT)
}

#[must_use]
pub(crate) fn strip_trailing_slash(url: &str) -> &str {
    url.strip_suffix('/').unwrap_or(url)
}

fn client_builder(accept_invalid_certificates: bool) -> reqwest::ClientBuilder {
    let builder = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy();
    if accept_invalid_certificates {
        builder.danger_accept_invalid_certs(true)
    } else {
        builder
    }
}

impl ProviderHttp {
    pub(crate) fn new(config: ProviderHttpConfig) -> Result<Self, CoreError> {
        let client = client_builder(config.accept_invalid_certificates)
            .build()
            .map_err(|err| {
                let app_text = format!(
                    "{}: http client setup failed {MESSAGE_SEPARATOR} ",
                    config.provider_id
                );
                detail_message_error(
                    ErrorCategory::InternalAppError,
                    &app_text,
                    &err.without_url().to_string(),
                )
            })?;
        Ok(Self {
            provider_id: config.provider_id,
            base_url: config.base_url,
            client,
            timeout: config.timeout,
            auth: config.auth,
            error_mapper: config.error_mapper,
        })
    }

    pub(crate) async fn execute(&self, request: ExecuteRequest<'_>) -> Result<Value, CoreError> {
        let response = self.request(request).await?;
        if !response.status().is_success() {
            return Err(self.reject_response(response).await);
        }
        read_json_body(response, &self.provider_id).await
    }

    pub(crate) async fn execute_or_null(
        &self,
        request: ExecuteRequest<'_>,
    ) -> Result<Option<Value>, CoreError> {
        let response = self.request(request).await?;
        if response.status().as_u16() == 404 {
            return Ok(None);
        }
        if !response.status().is_success() {
            return Err(self.reject_response(response).await);
        }
        read_json_body(response, &self.provider_id).await.map(Some)
    }

    async fn request(&self, request: ExecuteRequest<'_>) -> Result<Response, CoreError> {
        let url = format!("{}{}", self.base_url, request.path);
        #[cfg(feature = "parity-harness")]
        let target_url = super::parity::route_url(&url)
            .map_err(|detail| self.network_wrap(ErrorCategory::EndpointUnreachable, &detail))?;
        #[cfg(not(feature = "parity-harness"))]
        let target_url = url;
        let mut headers = HeaderMap::new();
        self.insert_header(
            &mut headers,
            "accept",
            request.accept.unwrap_or("application/json"),
        )?;
        for (name, value) in &request.extra_headers {
            self.insert_header(&mut headers, name, value)?;
        }
        if let Some(auth) = &self.auth {
            for (name, value) in auth.request_headers().await? {
                self.insert_header(&mut headers, &name, &value)?;
            }
        }
        let mut builder = match request.method {
            HttpMethod::Get => self.client.get(target_url.as_str()),
            HttpMethod::Post => self.client.post(target_url.as_str()),
        };
        if let Some(body) = request.body {
            match body {
                RequestBody::Form(pairs) => {
                    headers.entry(reqwest::header::CONTENT_TYPE).or_insert(
                        HeaderValue::from_static("application/x-www-form-urlencoded"),
                    );
                    builder = builder.body(form_body(&pairs));
                }
                RequestBody::Multipart(form) => {
                    builder = builder.multipart(form);
                }
            }
        }
        let effective_timeout = request.timeout.unwrap_or(self.timeout);
        #[cfg(feature = "parity-harness")]
        for (name, value) in super::parity::headers_for(&url) {
            self.insert_header(&mut headers, &name, &value)?;
        }
        self.send(builder.headers(headers), effective_timeout).await
    }

    pub(super) async fn send(
        &self,
        builder: reqwest::RequestBuilder,
        timeout: Duration,
    ) -> Result<Response, CoreError> {
        builder
            .timeout(timeout)
            .send()
            .await
            .map_err(|err| self.network_error(err))
    }

    pub(super) async fn reject_response(&self, mut response: Response) -> CoreError {
        let status = response.status();
        if is_redirect(status) {
            return redirect_error(&self.provider_id, status);
        }
        let body = read_error_body(&mut response).await;
        self.error_mapper.map_error(status.as_u16(), body)
    }

    fn network_error(&self, err: reqwest::Error) -> CoreError {
        let err = err.without_url();
        self.network_wrap(send_error_category(&err), &err.to_string())
    }

    pub(super) fn network_wrap(&self, category: ErrorCategory, detail: &str) -> CoreError {
        let app_text = format!("{}: network error {MESSAGE_SEPARATOR} ", self.provider_id);
        detail_message_error(category, &app_text, detail)
    }

    fn insert_header(
        &self,
        headers: &mut HeaderMap,
        name: &str,
        value: &str,
    ) -> Result<(), CoreError> {
        let header_name = HeaderName::from_bytes(name.as_bytes())
            .map_err(|err| self.invalid_header_error(&err))?;
        let header_value =
            HeaderValue::from_str(value).map_err(|err| self.invalid_header_error(&err))?;
        headers.insert(header_name, header_value);
        Ok(())
    }

    fn invalid_header_error(&self, err: &dyn std::error::Error) -> CoreError {
        self.network_wrap(ErrorCategory::EndpointUnreachable, &err.to_string())
    }
}

fn is_redirect(status: reqwest::StatusCode) -> bool {
    (300..400).contains(&status.as_u16())
}

fn redirect_error(provider_id: &str, status: reqwest::StatusCode) -> CoreError {
    app_message_error(
        ErrorCategory::EndpointUnreachable,
        &format!(
            "{provider_id}: endpoint answered with a redirect (HTTP {}) {MESSAGE_SEPARATOR} \
             Redirects are not followed; use the final URL as the endpoint in Settings.",
            status.as_u16()
        ),
    )
}

fn form_body(pairs: &[(String, String)]) -> String {
    let mut body = String::new();
    for (index, (name, value)) in pairs.iter().enumerate() {
        if index > 0 {
            body.push('&');
        }
        body.push_str(&url_search_param(name));
        body.push('=');
        body.push_str(&url_search_param(value));
    }
    body
}

fn url_search_param(text: &str) -> String {
    let mut encoded = String::new();
    for byte in text.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'*' => {
                encoded.push(char::from(*byte));
            }
            b' ' => encoded.push('+'),
            other => {
                let _ = write!(encoded, "%{other:02X}");
            }
        }
    }
    encoded
}
