use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

use crate::error::{CoreError, ErrorCategory};
use crate::http::server::{CapturedRequest, FakeServer};
use crate::providers::contract::{
    DocumentTranslationInput, ProviderTranslationInput, TranslationProvider,
};
use crate::providers::descriptor::{AdapterDeps, SecretReader};
use crate::providers::libretranslate::provider_descriptor;
use crate::providers::test_support::{FixedClock, NoopSleeper};
use crate::types::translation::SourceLanguageSelection;

pub(crate) fn libre_settings(base_url: &str) -> Value {
    json!({
        "enabled": true,
        "endpoint": base_url,
        "apiKey": null,
        "requestTimeoutMs": 5000,
        "allowSelfSignedTls": false,
    })
}

pub(crate) fn fixed_secret(value: Option<&'static str>) -> (SecretReader, Arc<Mutex<usize>>) {
    let reads = Arc::new(Mutex::new(0_usize));
    let counter = Arc::clone(&reads);
    let reader: SecretReader = Arc::new(move |_field: &str| {
        *counter.lock().unwrap() += 1;
        Ok(value.map(str::to_owned))
    });
    (reader, reads)
}

pub(crate) fn build_adapter(
    settings: Value,
    secret: Option<&'static str>,
) -> (Arc<dyn TranslationProvider>, Arc<Mutex<usize>>) {
    let (get_secret, reads) = fixed_secret(secret);
    let adapter = (provider_descriptor().create_adapter)(AdapterDeps {
        settings,
        get_secret,
        clock: Arc::new(FixedClock),
        sleeper: Arc::new(NoopSleeper),
        token_url_override: None,
        api_base_url_override: None,
    })
    .unwrap();
    (adapter, reads)
}

pub(crate) fn translation_input(
    text: &str,
    source: SourceLanguageSelection,
    target_language: &str,
    format: Option<String>,
) -> ProviderTranslationInput {
    ProviderTranslationInput {
        text: text.to_owned(),
        source,
        target_language: target_language.to_owned(),
        format,
    }
}

pub(crate) fn document_input(source: SourceLanguageSelection) -> DocumentTranslationInput {
    DocumentTranslationInput {
        file_name: "report.pdf".to_owned(),
        content: vec![1, 2, 3, 4],
        source,
        target_language: "ru".to_owned(),
    }
}

pub(crate) fn request_bodies(server: &FakeServer) -> Vec<String> {
    server
        .requests()
        .iter()
        .map(CapturedRequest::body_text)
        .collect()
}

pub(crate) fn request_paths(server: &FakeServer) -> Vec<String> {
    server
        .requests()
        .iter()
        .map(|request| request.path.clone())
        .collect()
}

pub(crate) fn assert_error(error: &CoreError, category: ErrorCategory, message: &str) {
    assert_eq!(error.category(), category);
    assert_eq!(error.error_name(), "AppError");
    assert_eq!(error.parts().message, message);
}
