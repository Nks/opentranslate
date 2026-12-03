use std::path::Path;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use base64::Engine as _;
use serde_json::{Value, json};

use crate::error::CoreError;
use crate::history::{Clock, iso_utc};
use crate::http::BoxFuture;
use crate::http::server::{CapturedRequest, FakeServer, fake_server};
use crate::http::server_script::ScriptedResponse;

use super::sleeper::Sleeper;
use super::{GoogleTokenClient, GoogleTokenClientConfig};

pub(crate) const CLIENT_EMAIL: &str = "auth-test@translator-testing.iam.gserviceaccount.com";
pub(crate) const START_NOW_MS: i64 = 1_700_000_000_000;
pub(crate) const IAT_SECONDS: i64 = 1_700_000_000;
pub(crate) const DEFAULT_TEST_REQUEST_TIMEOUT: Duration = Duration::from_secs(15);

pub(crate) struct FakeClock {
    now_ms: AtomicI64,
}

impl FakeClock {
    pub(crate) fn advance(&self, ms: i64) {
        self.now_ms.fetch_add(ms, Ordering::SeqCst);
    }
}

impl Default for FakeClock {
    fn default() -> Self {
        Self {
            now_ms: AtomicI64::new(START_NOW_MS),
        }
    }
}

impl Clock for FakeClock {
    fn now_ms(&self) -> i64 {
        self.now_ms.load(Ordering::SeqCst)
    }

    fn now_iso(&self) -> String {
        iso_utc(self.now_ms())
    }
}

#[derive(Default)]
pub(crate) struct RecordingSleeper {
    delays: Mutex<Vec<Duration>>,
}

impl RecordingSleeper {
    fn delays_lock(&self) -> MutexGuard<'_, Vec<Duration>> {
        self.delays.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn delays_taken(&self) -> Vec<Duration> {
        self.delays_lock().clone()
    }
}

impl Sleeper for RecordingSleeper {
    fn sleep(&self, duration: Duration) -> BoxFuture<'_, ()> {
        self.delays_lock().push(duration);
        Box::pin(async {})
    }
}

pub(crate) struct TestKey {
    pub(crate) private_pem: String,
    pub(crate) public_der: Vec<u8>,
}

pub(crate) fn test_key() -> TestKey {
    use aws_lc_rs::encoding::AsDer as _;
    use aws_lc_rs::signature::KeyPair as _;

    let pair =
        aws_lc_rs::rsa::KeyPair::generate(aws_lc_rs::rsa::KeySize::Rsa2048).expect("rsa test key");
    let pkcs8 = pair.as_der().expect("pkcs8 export");
    TestKey {
        private_pem: pem_private_key(pkcs8.as_ref()),
        public_der: pair.public_key().as_ref().to_vec(),
    }
}

fn pem_private_key(der: &[u8]) -> String {
    let encoded = base64::engine::general_purpose::STANDARD.encode(der);
    let mut pem = String::from("-----BEGIN PRIVATE KEY-----\n");
    for chunk in encoded.as_bytes().chunks(64) {
        pem.push_str(core::str::from_utf8(chunk).expect("base64 ascii"));
        pem.push('\n');
    }
    pem.push_str("-----END PRIVATE KEY-----\n");
    pem
}

pub(crate) fn write_credentials(dir: &Path, key: &TestKey) -> String {
    write_credentials_json(
        dir,
        &json!({
            "client_email": CLIENT_EMAIL,
            "private_key": key.private_pem,
            "project_id": "translator-testing",
        }),
    )
}

pub(crate) fn write_credentials_json(dir: &Path, value: &Value) -> String {
    let path = dir.join("service-account.json");
    std::fs::write(
        &path,
        serde_json::to_string(value).expect("credentials json"),
    )
    .expect("write credentials");
    path.to_str().expect("utf-8 temp path").to_owned()
}

pub(crate) fn write_credentials_text(dir: &Path, text: &str) -> String {
    let path = dir.join("service-account.json");
    std::fs::write(&path, text).expect("write credentials");
    path.to_str().expect("utf-8 temp path").to_owned()
}

pub(crate) struct TestClient {
    pub(crate) token_client: GoogleTokenClient,
    pub(crate) clock: Arc<FakeClock>,
    pub(crate) sleeper: Arc<RecordingSleeper>,
}

impl TestClient {
    pub(crate) async fn token(&self) -> Result<String, CoreError> {
        self.token_client.get_access_token().await
    }
}

pub(crate) fn build_client(token_url: String, credentials_path: String) -> TestClient {
    build_client_with_timeout(token_url, credentials_path, DEFAULT_TEST_REQUEST_TIMEOUT)
}

pub(crate) fn build_client_with_timeout(
    token_url: String,
    credentials_path: String,
    request_timeout: Duration,
) -> TestClient {
    let clock = Arc::new(FakeClock::default());
    let sleeper = Arc::new(RecordingSleeper::default());
    let token_client = GoogleTokenClient::new(GoogleTokenClientConfig {
        credentials_json_path: credentials_path,
        token_url,
        request_timeout,
        clock: Arc::clone(&clock) as Arc<dyn Clock>,
        sleeper: Arc::clone(&sleeper) as Arc<dyn Sleeper>,
    })
    .expect("token client");
    TestClient {
        token_client,
        clock,
        sleeper,
    }
}

pub(crate) struct Fixture {
    pub(crate) server: FakeServer,
    pub(crate) key: TestKey,
    pub(crate) client: TestClient,
    _dir: tempfile::TempDir,
}

pub(crate) async fn fixture(responses: Vec<ScriptedResponse>) -> Fixture {
    let server = fake_server(responses).await;
    let key = test_key();
    let dir = tempfile::tempdir().expect("temp dir");
    let path = write_credentials(dir.path(), &key);
    let client = build_client(server.url_for("/token"), path);
    Fixture {
        server,
        key,
        client,
        _dir: dir,
    }
}

pub(crate) fn token_json(access_token: &str) -> ScriptedResponse {
    body_json(&format!(
        "{{\"access_token\":\"{access_token}\",\"expires_in\":3600,\"token_type\":\"Bearer\"}}"
    ))
}

pub(crate) fn body_json(body: &str) -> ScriptedResponse {
    ScriptedResponse::status(200).json(body)
}

pub(crate) fn status_json(status: u16, body: &str) -> ScriptedResponse {
    ScriptedResponse::status(status).json(body)
}

pub(crate) fn status_text(status: u16, body: &str) -> ScriptedResponse {
    ScriptedResponse::status(status).text(body)
}

const GRANT_FORM_PREFIX: &str =
    "grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Ajwt-bearer&assertion=";

pub(crate) fn assertion_from_request(request: &CapturedRequest) -> String {
    let body = request.body_text();
    let (before, assertion) = body
        .split_once(GRANT_FORM_PREFIX)
        .expect("token form wire bytes");
    assert!(before.is_empty(), "assertion must follow the grant field");
    assertion.to_owned()
}

pub(crate) fn split_assertion(assertion: &str) -> (String, String, String) {
    let mut segments = assertion.split('.');
    let header = segments.next().expect("header segment");
    let payload = segments.next().expect("payload segment");
    let signature = segments.next().expect("signature segment");
    assert!(segments.next().is_none(), "jws has three segments");
    (
        decode_url_safe_segment(header),
        decode_url_safe_segment(payload),
        signature.to_owned(),
    )
}

fn decode_url_safe_segment(segment: &str) -> String {
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(segment)
        .expect("base64url segment");
    String::from_utf8(bytes).expect("utf-8 segment")
}
