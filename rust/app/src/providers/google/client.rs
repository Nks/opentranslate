use std::fmt::Write as _;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::OnceCell;

use crate::error::CoreError;
use crate::http::{
    BoxFuture, ExecuteRequest, HttpMethod, ProviderHttp, ProviderHttpConfig, RequestBody,
};
use crate::providers::contract::{ProviderTranslationInput, TranslationProvider};
use crate::providers::descriptor::SecretReader;
use crate::types::languages::Language;
use crate::types::translation::{
    LanguageDetectionResult, SourceLanguageSelection, TranslationOutput,
};

use super::PROVIDER_ID;
use super::SECRET_FIELD;
use super::adapter::GoogleTranslateAdapter;
use super::auth::GoogleTokenClient;
use super::mapper::{
    GoogleErrorMapper, map_google_detection, map_google_languages, map_google_translation,
};

pub(crate) trait TokenProvider: Send + Sync {
    fn access_token(&self) -> BoxFuture<'_, Result<String, CoreError>>;
}

impl TokenProvider for GoogleTokenClient {
    fn access_token(&self) -> BoxFuture<'_, Result<String, CoreError>> {
        Box::pin(self.get_access_token())
    }
}

pub(crate) enum GoogleAuth {
    ApiKey {
        get_secret: SecretReader,
        inline_key: String,
        resolved_key: OnceCell<String>,
    },
    Bearer(Arc<dyn TokenProvider>),
}

struct AuthorizedTarget {
    path: String,
    headers: Vec<(String, String)>,
}

pub(crate) struct GoogleHttpClient {
    http: ProviderHttp,
    auth: GoogleAuth,
}

impl GoogleHttpClient {
    pub(crate) fn new(
        base_url: &str,
        request_timeout: Duration,
        auth: GoogleAuth,
    ) -> Result<Self, CoreError> {
        Ok(Self {
            http: ProviderHttp::new(ProviderHttpConfig {
                provider_id: PROVIDER_ID.to_owned(),
                base_url: base_url.to_owned(),
                timeout: request_timeout,
                accept_invalid_certificates: false,
                auth: None,
                error_mapper: Arc::new(GoogleErrorMapper),
            })?,
            auth,
        })
    }

    pub(crate) fn into_adapter(self) -> Arc<dyn TranslationProvider> {
        Arc::new(GoogleTranslateAdapter::new(self))
    }

    pub(crate) async fn list_languages(&self) -> Result<Vec<Language>, CoreError> {
        let target = self.authorized("/languages?target=en").await?;
        let native = self
            .http
            .execute(get_request(&target.path, target.headers))
            .await?;
        map_google_languages(&native)
    }

    pub(crate) async fn detect(&self, text: &str) -> Result<LanguageDetectionResult, CoreError> {
        let target = self.authorized("/detect").await?;
        let native = self
            .http
            .execute(post_request(
                &target.path,
                RequestBody::Form(vec![("q".to_owned(), text.to_owned())]),
                target.headers,
            ))
            .await?;
        map_google_detection(&native)
    }

    pub(crate) async fn translate(
        &self,
        input: ProviderTranslationInput,
    ) -> Result<TranslationOutput, CoreError> {
        let mut form = vec![
            ("q".to_owned(), input.text),
            ("target".to_owned(), input.target_language),
            (
                "format".to_owned(),
                input.format.unwrap_or_else(|| "text".to_owned()),
            ),
        ];
        if let SourceLanguageSelection::Explicit { code } = &input.source {
            form.push(("source".to_owned(), code.clone()));
        }
        let target = self.authorized("").await?;
        let native = self
            .http
            .execute(post_request(
                &target.path,
                RequestBody::Form(form),
                target.headers,
            ))
            .await?;
        map_google_translation(&native)
    }

    async fn authorized(&self, path: &str) -> Result<AuthorizedTarget, CoreError> {
        match &self.auth {
            GoogleAuth::ApiKey {
                get_secret,
                inline_key,
                resolved_key,
            } => {
                let key = resolved_key
                    .get_or_try_init(|| async { read_api_key(get_secret, inline_key) })
                    .await?;
                Ok(AuthorizedTarget {
                    path: with_api_key(path, key),
                    headers: Vec::new(),
                })
            }
            GoogleAuth::Bearer(provider) => Ok(AuthorizedTarget {
                path: path.to_owned(),
                headers: vec![(
                    "authorization".to_owned(),
                    format!("Bearer {}", provider.access_token().await?),
                )],
            }),
        }
    }
}

fn read_api_key(get_secret: &SecretReader, inline_key: &str) -> Result<String, CoreError> {
    let vault_key = (get_secret)(SECRET_FIELD)?;
    Ok(vault_key
        .filter(|key| !key.is_empty())
        .unwrap_or_else(|| inline_key.to_owned()))
}

fn with_api_key(path: &str, api_key: &str) -> String {
    if api_key.is_empty() {
        return path.to_owned();
    }
    let separator = if path.contains('?') { '&' } else { '?' };
    format!("{path}{separator}key={}", encode_uri_component(api_key))
}

fn encode_uri_component(text: &str) -> String {
    let mut encoded = String::new();
    for byte in text.as_bytes() {
        match byte {
            b'A'..=b'Z'
            | b'a'..=b'z'
            | b'0'..=b'9'
            | b'-'
            | b'_'
            | b'.'
            | b'!'
            | b'~'
            | b'*'
            | b'\''
            | b'('
            | b')' => encoded.push(char::from(*byte)),
            other => {
                let _ = write!(encoded, "%{other:02X}");
            }
        }
    }
    encoded
}

fn get_request(path: &str, extra_headers: Vec<(String, String)>) -> ExecuteRequest<'_> {
    ExecuteRequest {
        method: HttpMethod::Get,
        path,
        body: None,
        extra_headers,
        accept: None,
        timeout: None,
    }
}

fn post_request(
    path: &str,
    body: RequestBody,
    extra_headers: Vec<(String, String)>,
) -> ExecuteRequest<'_> {
    ExecuteRequest {
        method: HttpMethod::Post,
        path,
        body: Some(body),
        extra_headers,
        accept: None,
        timeout: None,
    }
}
