mod assertion;
mod service_account;
mod sleeper;
mod token_request;

#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_errors;
#[cfg(test)]
mod tests_retry;

use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;

use crate::error::{CoreError, ErrorCategory};
use crate::history::Clock;
use crate::http::{ProviderErrorMapper, ProviderHttp, ProviderHttpConfig, detail_message_error};

use self::assertion::sign_assertion;
use self::service_account::ServiceAccount;
pub(crate) use self::sleeper::Sleeper;
use self::token_request::{TokenErrorMapper, fetch_token, parse_token_body};

pub(crate) const PROVIDER_ID: &str = "google";
pub(crate) const PRODUCTION_TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
pub(crate) const CLOUD_TRANSLATION_SCOPE: &str =
    "https://www.googleapis.com/auth/cloud-translation";
pub(crate) const GRANT_TYPE: &str = "urn:ietf:params:oauth:grant-type:jwt-bearer";
pub(crate) const TOKEN_FORM_CONTENT_TYPE: &str = "application/x-www-form-urlencoded;charset=UTF-8";
pub(crate) const ASSERTION_LIFETIME_SECONDS: i64 = 3600;
pub(crate) const EAGER_REFRESH_MARGIN_MS: i64 = 300_000;
pub(crate) const MS_PER_SECOND: i64 = 1000;
pub(crate) const MS_PER_SECOND_F64: f64 = 1_000.0;
pub(crate) const RETRY_DELAYS_MS: [Duration; 3] = [
    Duration::from_millis(100),
    Duration::from_millis(500),
    Duration::from_millis(1500),
];
pub(crate) const MAX_STATUS_RETRIES: usize = 3;
pub(crate) const MAX_NO_RESPONSE_RETRIES: usize = 2;
pub(crate) const TOKEN_REQUEST_NO_TIMEOUT: Duration = Duration::from_hours(876_000);
pub(crate) const COULD_NOT_REFRESH_MESSAGE: &str = "Could not refresh access token.";
pub(crate) const NETWORK_ERROR_APP_TEXT: &str = "google: network error \u{2014} ";
pub(crate) const FAILED_TOKEN_APP_TEXT: &str = "google: failed to obtain access token \u{2014} ";

pub(crate) struct GoogleTokenClientConfig {
    pub(crate) credentials_json_path: String,
    pub(crate) token_url: String,
    pub(crate) clock: Arc<dyn Clock>,
    pub(crate) sleeper: Arc<dyn Sleeper>,
}

pub(crate) struct GoogleTokenClient {
    credentials_json_path: String,
    http: ProviderHttp,
    mapper: Arc<TokenErrorMapper>,
    clock: Arc<dyn Clock>,
    sleeper: Arc<dyn Sleeper>,
    state: tokio::sync::Mutex<RefreshState>,
}

type SharedRefresh = Arc<tokio::sync::OnceCell<Result<String, CoreError>>>;

struct RefreshState {
    cache: Option<CachedToken>,
    in_flight: Option<SharedRefresh>,
}

pub(crate) struct CachedToken {
    pub(crate) access_token: String,
    pub(crate) expires_at: Option<i64>,
}

pub(crate) enum RefreshError {
    Inner(String),
}

impl GoogleTokenClient {
    pub(crate) fn new(config: GoogleTokenClientConfig) -> Result<Self, CoreError> {
        let mapper = Arc::new(TokenErrorMapper::default());
        let http = ProviderHttp::new(ProviderHttpConfig {
            provider_id: PROVIDER_ID.to_owned(),
            base_url: config.token_url,
            timeout: TOKEN_REQUEST_NO_TIMEOUT,
            accept_invalid_certificates: false,
            auth: None,
            error_mapper: Arc::clone(&mapper) as Arc<dyn ProviderErrorMapper>,
        })?;
        Ok(Self {
            credentials_json_path: config.credentials_json_path,
            http,
            mapper,
            clock: config.clock,
            sleeper: config.sleeper,
            state: tokio::sync::Mutex::new(RefreshState {
                cache: None,
                in_flight: None,
            }),
        })
    }

    pub(crate) async fn get_access_token(&self) -> Result<String, CoreError> {
        let now_ms = self.clock.now_ms();
        let shared = {
            let mut state = self.state.lock().await;
            if let Some(cached) = state.cache.as_ref().filter(|cached| {
                cached.expires_at.is_none_or(|expires_at| {
                    expires_at > now_ms.saturating_add(EAGER_REFRESH_MARGIN_MS)
                })
            }) {
                return Ok(cached.access_token.clone());
            }
            if let Some(in_flight) = state.in_flight.clone() {
                in_flight
            } else {
                let fresh: SharedRefresh = Arc::new(tokio::sync::OnceCell::new());
                state.in_flight = Some(Arc::clone(&fresh));
                fresh
            }
        };
        shared.get_or_init(|| self.run_refresh()).await.clone()
    }

    async fn run_refresh(&self) -> Result<String, CoreError> {
        let (refreshed, outcome) = match self.refresh().await {
            Ok(cached) => {
                let token = cached.access_token.clone();
                (Some(cached), Ok(token))
            }
            Err(RefreshError::Inner(message)) => (None, Err(token_failure(&message))),
        };
        let mut state = self.state.lock().await;
        state.in_flight = None;
        if refreshed.is_some() {
            state.cache = refreshed;
        }
        outcome
    }

    async fn refresh(&self) -> Result<CachedToken, RefreshError> {
        let account =
            ServiceAccount::load(&self.credentials_json_path).map_err(RefreshError::Inner)?;
        let iat_seconds = self.clock.now_ms().div_euclid(MS_PER_SECOND);
        let assertion = sign_assertion(&account, iat_seconds).map_err(RefreshError::Inner)?;
        let body = fetch_token(&self.http, &self.mapper, self.sleeper.as_ref(), &assertion).await?;
        parse_token_body(&body, self.clock.now_ms())
    }
}

#[must_use]
pub(crate) fn token_failure(message: &str) -> CoreError {
    detail_message_error(
        ErrorCategory::AuthenticationFailure,
        FAILED_TOKEN_APP_TEXT,
        message,
    )
}

#[must_use]
pub(crate) fn is_truthy_js(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::String(text) => !text.is_empty(),
        Value::Number(number) => number.as_f64().is_some_and(|number| number != 0.0),
        Value::Array(_) | Value::Object(_) => true,
    }
}
