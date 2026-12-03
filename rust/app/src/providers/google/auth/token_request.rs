use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, from_value};

use crate::error::{CoreError, ErrorCategory, ErrorParts, map_http_status_to_category};
use crate::http::{
    ExecuteRequest, HttpMethod, ProviderErrorMapper, ProviderHttp, RequestBody, error_from_parts,
};

use super::sleeper::Sleeper;
use super::{
    COULD_NOT_REFRESH_MESSAGE, CachedToken, GRANT_TYPE, MAX_NO_RESPONSE_RETRIES,
    MAX_STATUS_RETRIES, MS_PER_SECOND_F64, NETWORK_ERROR_APP_TEXT, RETRY_DELAYS_MS, RefreshError,
    TOKEN_FORM_CONTENT_TYPE,
};

const MAX_SERVER_TEXT_CHARS: usize = 200;
const MAX_EXPIRY_OFFSET_MS: i64 = 86_400_000;

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    expires_in: f64,
}

#[derive(Deserialize)]
struct ErrorBody {
    #[serde(default)]
    error: Option<Value>,
    #[serde(default)]
    error_description: Option<Value>,
}

pub(crate) struct TokenErrorMapper {
    last_status: Mutex<Option<u16>>,
}

impl Default for TokenErrorMapper {
    fn default() -> Self {
        Self {
            last_status: Mutex::new(None),
        }
    }
}

impl TokenErrorMapper {
    fn last(&self) -> MutexGuard<'_, Option<u16>> {
        self.last_status
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn begin_attempt(&self) {
        *self.last() = None;
    }

    pub(crate) fn last_attempt_status(&self) -> Option<u16> {
        *self.last()
    }
}

impl ProviderErrorMapper for TokenErrorMapper {
    fn map_error(&self, status: u16, body: Option<Value>) -> CoreError {
        let message = compose_token_error(status, body.as_ref());
        *self.last() = Some(status);
        error_from_parts(
            token_error_category(status),
            ErrorParts::app("AppError", &message),
        )
    }
}

#[must_use]
pub(crate) fn token_error_category(status: u16) -> ErrorCategory {
    match status {
        400 | 401 | 403 => ErrorCategory::AuthenticationFailure,
        408 => ErrorCategory::EndpointUnreachable,
        _ => map_http_status_to_category(status),
    }
}

#[must_use]
pub(crate) fn compose_token_error(status: u16, body: Option<&Value>) -> String {
    let parsed = body.and_then(|value| object_from_value::<ErrorBody>(value.clone()));
    match server_text(parsed.as_ref().and_then(|body| body.error.as_ref())) {
        Some(error) => {
            match server_text(
                parsed
                    .as_ref()
                    .and_then(|body| body.error_description.as_ref()),
            ) {
                Some(description) => format!("{error}: {description}"),
                None => error,
            }
        }
        None => format!("google: token endpoint returned HTTP status {status}"),
    }
}

fn server_text(value: Option<&Value>) -> Option<String> {
    value
        .and_then(Value::as_str)
        .filter(|text| !text.is_empty())
        .map(|text| text.chars().take(MAX_SERVER_TEXT_CHARS).collect())
}

#[must_use]
pub(crate) fn is_retryable_status(status: u16) -> bool {
    status == 408 || status == 429 || (500..=599).contains(&status)
}

fn is_network_failure(err: &CoreError) -> bool {
    err.category() == ErrorCategory::EndpointUnreachable
        && err.parts().app_text == NETWORK_ERROR_APP_TEXT
}

pub(crate) async fn fetch_token(
    http: &ProviderHttp,
    mapper: &TokenErrorMapper,
    sleeper: &dyn Sleeper,
    assertion: &str,
) -> Result<Value, RefreshError> {
    let mut attempts: usize = 0;
    loop {
        mapper.begin_attempt();
        match http.execute(assertion_request(assertion)).await {
            Ok(value) => return Ok(value),
            Err(err) => {
                attempts += 1;
                let retryable = match mapper.last_attempt_status() {
                    Some(status) => is_retryable_status(status) && attempts <= MAX_STATUS_RETRIES,
                    None => is_network_failure(&err) && attempts <= MAX_NO_RESPONSE_RETRIES,
                };
                if !retryable {
                    return Err(RefreshError::Inner(
                        err.category(),
                        err.parts().message.clone(),
                    ));
                }
                sleeper.sleep(RETRY_DELAYS_MS[attempts - 1]).await;
            }
        }
    }
}

fn assertion_request(assertion: &str) -> ExecuteRequest<'_> {
    ExecuteRequest {
        method: HttpMethod::Post,
        path: "",
        body: Some(RequestBody::Form(vec![
            ("grant_type".to_owned(), GRANT_TYPE.to_owned()),
            ("assertion".to_owned(), assertion.to_owned()),
        ])),
        extra_headers: vec![(
            "content-type".to_owned(),
            TOKEN_FORM_CONTENT_TYPE.to_owned(),
        )],
        accept: None,
        timeout: None,
    }
}

pub(crate) fn parse_token_body(
    body: Value,
    handled_at_ms: i64,
) -> Result<CachedToken, RefreshError> {
    let Some(parsed) = object_from_value::<TokenResponse>(body) else {
        return Err(malformed_token_response());
    };
    if parsed.access_token.is_empty() {
        return Err(malformed_token_response());
    }
    let Some(offset_ms) = expiry_offset_ms(parsed.expires_in) else {
        return Err(malformed_token_response());
    };
    Ok(CachedToken {
        access_token: parsed.access_token,
        expires_at: handled_at_ms.saturating_add(offset_ms),
    })
}

fn object_from_value<T>(value: Value) -> Option<T>
where
    T: DeserializeOwned,
{
    if value.is_object() {
        from_value::<T>(value).ok()
    } else {
        None
    }
}

fn malformed_token_response() -> RefreshError {
    RefreshError::Inner(
        ErrorCategory::InvalidProviderResponse,
        COULD_NOT_REFRESH_MESSAGE.to_owned(),
    )
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "the saturating as-cast parks out-of-range expires_in at the i64 bounds, then the cap applies"
)]
fn expiry_offset_ms(expires_in: f64) -> Option<i64> {
    if !expires_in.is_finite() || expires_in < 0.0 {
        return None;
    }
    Some(((expires_in * MS_PER_SECOND_F64) as i64).min(MAX_EXPIRY_OFFSET_MS))
}
