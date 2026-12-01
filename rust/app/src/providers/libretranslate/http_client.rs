use std::sync::Arc;
use std::time::Duration;

use crate::error::{CoreError, ErrorCategory};
use crate::http::{
    ExecuteRequest, HttpMethod, ProviderHttp, ProviderHttpConfig, RequestBody, app_message_error,
    document_request_timeout, strip_trailing_slash,
};
use crate::providers::descriptor::SecretReader;
use crate::types::languages::Language;
use crate::types::translation::{LanguageDetectionResult, TranslationOutput};

use super::MAX_DOCUMENT_DOWNLOAD_BYTES;
use super::PROVIDER_ID;
use super::SECRET_FIELD;
use super::adapter::LibreTranslateAdapter;
use super::mapper::{
    LibreTranslateErrorMapper, map_libre_detection, map_libre_file_formats,
    map_libre_file_translation, map_libre_languages, map_libre_translation, to_libre_source_code,
};
use super::settings::LibreTranslateSettings;
use crate::providers::contract::{
    DocumentTranslationInput, ProviderTranslationInput, TranslationProvider,
};

pub(crate) struct LibreHttpClient {
    http: ProviderHttp,
    get_secret: SecretReader,
    document_timeout: Duration,
}

impl LibreHttpClient {
    pub(crate) fn new(
        settings: &LibreTranslateSettings,
        get_secret: SecretReader,
    ) -> Result<Self, CoreError> {
        let http = ProviderHttp::new(ProviderHttpConfig {
            provider_id: PROVIDER_ID.to_owned(),
            base_url: strip_trailing_slash(&settings.endpoint).to_owned(),
            timeout: settings.request_timeout,
            accept_invalid_certificates: settings.allow_self_signed_tls,
            auth: None,
            error_mapper: Arc::new(LibreTranslateErrorMapper),
        })?;
        Ok(Self {
            http,
            get_secret,
            document_timeout: document_request_timeout(settings.request_timeout),
        })
    }

    pub(crate) fn into_adapter(self) -> Arc<dyn TranslationProvider> {
        Arc::new(LibreTranslateAdapter::new(self))
    }

    pub(crate) async fn list_languages(&self) -> Result<Vec<Language>, CoreError> {
        let native = self.http.execute(get_request("/languages")).await?;
        map_libre_languages(&native)
    }

    pub(crate) async fn detect(&self, text: &str) -> Result<LanguageDetectionResult, CoreError> {
        let mut form = vec![("q".to_owned(), text.to_owned())];
        self.with_api_key(&mut form)?;
        let native = self
            .http
            .execute(post_request("/detect", RequestBody::Form(form)))
            .await?;
        map_libre_detection(&native)
    }

    pub(crate) async fn translate(
        &self,
        input: ProviderTranslationInput,
    ) -> Result<TranslationOutput, CoreError> {
        let mut form = vec![
            ("q".to_owned(), input.text),
            (
                "source".to_owned(),
                to_libre_source_code(&input.source).to_owned(),
            ),
            ("target".to_owned(), input.target_language),
            (
                "format".to_owned(),
                input.format.unwrap_or_else(|| "text".to_owned()),
            ),
        ];
        self.with_api_key(&mut form)?;
        let native = self
            .http
            .execute(post_request("/translate", RequestBody::Form(form)))
            .await?;
        map_libre_translation(&native)
    }

    pub(crate) async fn fetch_document_formats(&self) -> Result<Vec<String>, CoreError> {
        let native = self
            .http
            .execute_or_null(get_request("/frontend/settings"))
            .await?;
        native.map_or_else(|| Ok(Vec::new()), |value| map_libre_file_formats(&value))
    }

    pub(crate) async fn probe_document_support(&self) -> bool {
        self.fetch_document_formats()
            .await
            .is_ok_and(|formats| !formats.is_empty())
    }

    pub(crate) async fn translate_file(
        &self,
        document: DocumentTranslationInput,
    ) -> Result<Vec<u8>, CoreError> {
        let source = to_libre_source_code(&document.source).to_owned();
        let file = reqwest::multipart::Part::bytes(document.content)
            .file_name(document.file_name)
            .mime_str("application/octet-stream")
            .map_err(|mime_error| {
                app_message_error(
                    ErrorCategory::InternalAppError,
                    &format!("libretranslate: file part mime type rejected: {mime_error}"),
                )
            })?;
        let mut form = reqwest::multipart::Form::new()
            .part("file", file)
            .text("source", source)
            .text("target", document.target_language);
        if let Some(api_key) = self.read_api_key()? {
            form = form.text("api_key", api_key);
        }
        let mut upload = post_request("/translate_file", RequestBody::Multipart(form));
        upload.timeout = Some(self.document_timeout);
        let native = self.http.execute(upload).await?;
        let url = map_libre_file_translation(&native)?;
        self.http
            .download(
                &url,
                MAX_DOCUMENT_DOWNLOAD_BYTES,
                Some(self.document_timeout),
            )
            .await
    }

    fn with_api_key(&self, form: &mut Vec<(String, String)>) -> Result<(), CoreError> {
        if let Some(api_key) = self.read_api_key()? {
            form.push(("api_key".to_owned(), api_key));
        }
        Ok(())
    }

    fn read_api_key(&self) -> Result<Option<String>, CoreError> {
        Ok((self.get_secret)(SECRET_FIELD)?.filter(|key| !key.is_empty()))
    }
}

fn get_request(path: &str) -> ExecuteRequest<'_> {
    ExecuteRequest {
        method: HttpMethod::Get,
        path,
        body: None,
        extra_headers: Vec::new(),
        accept: None,
        timeout: None,
    }
}

fn post_request(path: &str, body: RequestBody) -> ExecuteRequest<'_> {
    ExecuteRequest {
        method: HttpMethod::Post,
        path,
        body: Some(body),
        extra_headers: Vec::new(),
        accept: None,
        timeout: None,
    }
}
