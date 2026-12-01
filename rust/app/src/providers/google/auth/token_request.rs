use std::sync::{Mutex, MutexGuard, PoisonError};

use serde_json::Value;

use crate::error::{CoreError, ErrorCategory, ErrorParts};
use crate::http::{ExecuteRequest, HttpMethod, ProviderErrorMapper, ProviderHttp, RequestBody};
use crate::ported::js::js_trim;

use super::sleeper::Sleeper;
use super::{
    COULD_NOT_REFRESH_MESSAGE, CachedToken, GRANT_TYPE, MAX_NO_RESPONSE_RETRIES,
    MAX_STATUS_RETRIES, MS_PER_SECOND_F64, NETWORK_ERROR_APP_TEXT, RETRY_DELAYS_MS, RefreshError,
    TOKEN_FORM_CONTENT_TYPE, is_truthy_js,
};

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
        CoreError::AuthenticationFailure(ErrorParts::app("AppError", &message))
    }
}

#[must_use]
pub(crate) fn compose_token_error(status: u16, body: Option<&Value>) -> String {
    let object = body.and_then(Value::as_object);
    let error = object
        .and_then(|map| map.get("error"))
        .filter(|value| is_truthy_js(value));
    match error {
        Some(error) => {
            let description = object
                .and_then(|map| map.get("error_description"))
                .map_or_else(|| "undefined".to_owned(), js_render);
            format!("{}: {}", js_render(error), description)
        }
        None => format!("Request failed with status code {status}"),
    }
}

fn js_render(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Number(number) => number.to_string(),
        Value::Bool(flag) => flag.to_string(),
        Value::Null => "null".to_owned(),
        Value::Object(_) => "[object Object]".to_owned(),
        Value::Array(items) => items
            .iter()
            .map(js_render)
            .collect::<Vec<String>>()
            .join(","),
    }
}

#[must_use]
pub(crate) fn is_retryable_status(status: u16) -> bool {
    (100..=199).contains(&status) || status == 408 || status == 429 || (500..=599).contains(&status)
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
                    return Err(RefreshError::Inner(err.parts().message.clone()));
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
    body: &Value,
    handled_at_ms: i64,
) -> Result<CachedToken, RefreshError> {
    let Some(access_token) = body
        .get("access_token")
        .and_then(Value::as_str)
        .filter(|token| !token.is_empty())
    else {
        return Err(RefreshError::Inner(COULD_NOT_REFRESH_MESSAGE.to_owned()));
    };
    let expires_at = js_expiry_ms(body.get("expires_in"))
        .map(|expiry_ms| handled_at_ms.saturating_add(expiry_ms));
    Ok(CachedToken {
        access_token: access_token.to_owned(),
        expires_at,
    })
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "the saturating as-cast parks out-of-range JS exponents at the i64 bounds"
)]
fn js_expiry_ms(expires_in: Option<&Value>) -> Option<i64> {
    match expires_in.and_then(js_to_number) {
        None => Some(0),
        Some(seconds) if seconds.is_nan() => None,
        Some(seconds) => Some((seconds * MS_PER_SECOND_F64) as i64),
    }
}

fn js_to_number(value: &Value) -> Option<f64> {
    match value {
        Value::Null => None,
        Value::Bool(flag) => Some(if *flag { 1.0 } else { 0.0 }),
        Value::Number(number) => Some(number.as_f64().unwrap_or(f64::NAN)),
        Value::String(text) => Some(js_string_to_number(text)),
        Value::Array(_) | Value::Object(_) => Some(js_string_to_number(&js_render(value))),
    }
}

fn js_string_to_number(text: &str) -> f64 {
    let trimmed = js_trim(text);
    match trimmed {
        "" => 0.0,
        "Infinity" | "+Infinity" => f64::INFINITY,
        "-Infinity" => f64::NEG_INFINITY,
        other => match other.parse::<f64>() {
            Ok(number) if !number.is_infinite() || other.contains(['e', 'E']) => number,
            _ => f64::NAN,
        },
    }
}
