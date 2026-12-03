use reqwest::Url;

pub(crate) const ENDPOINT_NON_EMPTY_MESSAGE: &str = "endpoint must be a non-empty string";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum EndpointUrlError {
    Unparsable,
    NotHttp,
    ForbiddenPart,
}

impl EndpointUrlError {
    #[must_use]
    pub(crate) const fn message(self) -> &'static str {
        match self {
            Self::Unparsable => "Invalid URL",
            Self::NotHttp => "endpoint must use http or https",
            Self::ForbiddenPart => "endpoint must not carry user info, query or fragment",
        }
    }
}

pub(crate) fn endpoint_url_value(text: &str) -> Result<String, EndpointUrlError> {
    let Ok(url) = Url::parse(text.trim()) else {
        return Err(EndpointUrlError::Unparsable);
    };
    if !matches!(url.scheme(), "http" | "https") || url.host().is_none() {
        return Err(EndpointUrlError::NotHttp);
    }
    if !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(EndpointUrlError::ForbiddenPart);
    }
    Ok(canonical_form(&url))
}

fn canonical_form(url: &Url) -> String {
    let text = url.as_str();
    if url.path() == "/" {
        return text
            .strip_suffix('/')
            .map_or_else(|| text.to_owned(), str::to_owned);
    }
    text.to_owned()
}

#[cfg(test)]
mod tests;
