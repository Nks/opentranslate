use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use serde_json::json;
use tokio::sync::OnceCell;

use crate::error::{CoreError, ErrorCategory};
use crate::http::BoxFuture;
use crate::providers::contract::TranslationProvider;
use crate::providers::descriptor::SecretReader;
use crate::providers::google::auth::token_failure;
use crate::providers::google::client::{GoogleAuth, GoogleHttpClient, TokenProvider};

pub(crate) struct ServiceAccountFile {
    pub(crate) _dir: tempfile::TempDir,
    pub(crate) credentials_path: String,
}

pub(crate) fn service_account_file() -> ServiceAccountFile {
    use aws_lc_rs::encoding::AsDer as _;
    use base64::Engine as _;

    let pair =
        aws_lc_rs::rsa::KeyPair::generate(aws_lc_rs::rsa::KeySize::Rsa2048).expect("rsa test key");
    let pkcs8 = pair.as_der().expect("pkcs8 export");
    let encoded = base64::engine::general_purpose::STANDARD.encode(pkcs8.as_ref());
    let credentials = json!({
        "client_email": "registry-sa@translator-testing.iam.gserviceaccount.com",
        "private_key": private_key_pem(&encoded),
        "project_id": "translator-parity",
    });
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("service-account.json");
    std::fs::write(&path, credentials.to_string()).expect("write credentials");
    ServiceAccountFile {
        _dir: dir,
        credentials_path: path.to_str().expect("utf-8 temp path").to_owned(),
    }
}

fn private_key_pem(encoded: &str) -> String {
    let mut pem = String::from("-----BEGIN PRIVATE KEY-----\n");
    for chunk in encoded.as_bytes().chunks(64) {
        pem.push_str(core::str::from_utf8(chunk).expect("base64 ascii"));
        pem.push('\n');
    }
    pem.push_str("-----END PRIVATE KEY-----\n");
    pem
}

pub(crate) struct StaticBearer {
    pub(crate) token: &'static str,
    pub(crate) calls: AtomicUsize,
}

impl StaticBearer {
    pub(crate) fn new(token: &'static str) -> Arc<Self> {
        Arc::new(Self {
            token,
            calls: AtomicUsize::new(0),
        })
    }
}

impl TokenProvider for StaticBearer {
    fn access_token(&self) -> BoxFuture<'_, Result<String, CoreError>> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let token = self.token;
        Box::pin(async move { Ok(token.to_owned()) })
    }
}

pub(crate) struct FailingBearer;

impl TokenProvider for FailingBearer {
    fn access_token(&self) -> BoxFuture<'_, Result<String, CoreError>> {
        Box::pin(async move { Err(token_failure("invalid_grant: Provided JWT is invalid")) })
    }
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

pub(crate) fn build_api_key_adapter(
    base_url: &str,
    vault_key: Option<&'static str>,
    inline_key: &'static str,
) -> (Arc<dyn TranslationProvider>, Arc<Mutex<usize>>) {
    build_api_key_adapter_with_timeout(base_url, Duration::from_secs(5), vault_key, inline_key)
}

pub(crate) fn build_api_key_adapter_with_timeout(
    base_url: &str,
    timeout: Duration,
    vault_key: Option<&'static str>,
    inline_key: &'static str,
) -> (Arc<dyn TranslationProvider>, Arc<Mutex<usize>>) {
    let (get_secret, reads) = fixed_secret(vault_key);
    let client = GoogleHttpClient::new(
        base_url,
        timeout,
        GoogleAuth::ApiKey {
            get_secret,
            inline_key: inline_key.to_owned(),
            resolved_key: OnceCell::new(),
        },
    )
    .unwrap();
    (client.into_adapter(), reads)
}

pub(crate) fn build_bearer_adapter(
    base_url: &str,
    bearer: Arc<dyn TokenProvider>,
) -> Arc<dyn TranslationProvider> {
    let client =
        GoogleHttpClient::new(base_url, Duration::from_secs(5), GoogleAuth::Bearer(bearer))
            .unwrap();
    client.into_adapter()
}

pub(crate) fn assert_error(error: &CoreError, category: ErrorCategory, message: &str) {
    assert_eq!(error.category(), category);
    assert_eq!(error.error_name(), "AppError");
    assert_eq!(error.parts().message, message);
}
