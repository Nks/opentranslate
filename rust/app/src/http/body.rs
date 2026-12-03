use reqwest::Response;
use serde_json::Value;

use crate::error::{CoreError, ErrorCategory};

use super::transport::category_for_transport_error;
use super::{MESSAGE_SEPARATOR, app_message_error, detail_message_error};

pub(crate) const MAX_ERROR_BODY_BYTES: usize = 64 * 1024;
pub(crate) const MAX_JSON_BODY_BYTES: usize = 1024 * 1024;

pub(crate) enum BoundedBody {
    Complete(Vec<u8>),
    TooLarge,
}

pub(crate) async fn read_bounded(
    response: &mut Response,
    max_bytes: usize,
) -> Result<BoundedBody, reqwest::Error> {
    let mut collected = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        collected.extend_from_slice(&chunk);
        if collected.len() > max_bytes {
            return Ok(BoundedBody::TooLarge);
        }
    }
    Ok(BoundedBody::Complete(collected))
}

fn decoded_without_bom(bytes: &[u8]) -> String {
    let decoded = String::from_utf8_lossy(bytes);
    decoded
        .strip_prefix('\u{FEFF}')
        .unwrap_or(&decoded)
        .to_owned()
}

pub(crate) async fn read_error_body(response: &mut Response) -> Option<Value> {
    match read_bounded(response, MAX_ERROR_BODY_BYTES).await {
        Ok(BoundedBody::Complete(bytes)) => parse_json_or_text(decoded_without_bom(&bytes)),
        Err(_) | Ok(BoundedBody::TooLarge) => None,
    }
}

fn parse_json_or_text(text: String) -> Option<Value> {
    match serde_json::from_str::<Value>(&text) {
        Ok(Value::Null) => None,
        Ok(parsed) => Some(parsed),
        Err(_) => Some(Value::String(text)),
    }
}

pub(crate) async fn read_json_body(
    mut response: Response,
    provider_id: &str,
) -> Result<Value, CoreError> {
    let bounded = match read_bounded(&mut response, MAX_JSON_BODY_BYTES).await {
        Err(err) => {
            let app_text = format!("{provider_id}: response interrupted {MESSAGE_SEPARATOR} ");
            return Err(detail_message_error(
                category_for_transport_error(&err),
                &app_text,
                &err.without_url().to_string(),
            ));
        }
        Ok(bounded) => bounded,
    };
    match bounded {
        BoundedBody::TooLarge => Err(app_message_error(
            ErrorCategory::InvalidProviderResponse,
            &format!("{provider_id}: response body exceeds {MAX_JSON_BODY_BYTES} bytes"),
        )),
        BoundedBody::Complete(bytes) => serde_json::from_str::<Value>(&decoded_without_bom(&bytes))
            .map_err(|_| {
                app_message_error(
                    ErrorCategory::InvalidProviderResponse,
                    &format!("{provider_id}: response body is not valid JSON"),
                )
            }),
    }
}
