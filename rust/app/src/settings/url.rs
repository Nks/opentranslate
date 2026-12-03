use reqwest::Url;

use crate::settings::zod::{js_trim, strip_tabs_and_newlines};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum EndpointUrlError {
    Unparsable,
    NotHttp,
}

pub(crate) fn endpoint_url_value(text: &str) -> Result<String, EndpointUrlError> {
    let candidate = strip_tabs_and_newlines(js_trim(text));
    let Ok(url) = Url::parse(&candidate) else {
        return Err(EndpointUrlError::Unparsable);
    };
    if !matches!(url.scheme(), "http" | "https") || url.host().is_none() {
        return Err(EndpointUrlError::NotHttp);
    }
    Ok(candidate)
}

#[cfg(test)]
mod tests;
