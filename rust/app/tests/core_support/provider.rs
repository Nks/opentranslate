#![allow(dead_code)]

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use opentranslate_core::core::{Core, CoreDeps, CoreEndpoints};
use opentranslate_core::deps::{NoopCoreEvents, PathDataDir, Sleeper, TokioSleeper};
use opentranslate_core::secrets::SecretsVault;
use opentranslate_core::settings::SettingsPlatform;
use opentranslate_core::types::providers::{
    LanguageListRequest, ProviderSwitchRequest, ProviderSwitchResponse,
};
use opentranslate_core::types::settings::SettingsPatch;
use opentranslate_core::types::translation::TranslationInput;
use serde_json::{Value, json};

use super::fake_provider;
use super::{FixedClock, SeqIds, TempDir, default_file_value, request};

pub struct NoopSleeper;

impl Sleeper for NoopSleeper {
    fn sleep(&self, _duration: Duration) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(async {})
    }
}

pub struct ProviderHarness {
    pub dir: TempDir,
    pub core: Arc<Core>,
    pub clock: Arc<FixedClock>,
    pub provider: fake_provider::FakeProvider,
    pub vault_reads: Arc<Mutex<Vec<String>>>,
}

impl ProviderHarness {
    pub fn reads(&self) -> Vec<String> {
        self.vault_reads.lock().unwrap().clone()
    }
}

pub async fn provider_harness(
    script: Vec<fake_provider::Reply>,
    providers: impl FnOnce(&str) -> Value,
) -> ProviderHarness {
    let provider = fake_provider::FakeProvider::start(script).await;
    let dir = TempDir::new();
    let mut file = default_file_value();
    file["providers"] = providers(&provider.origin);
    dir.write_settings(&file);
    let clock = Arc::new(FixedClock::new(super::START_MS));
    let vault_reads = Arc::new(Mutex::new(Vec::new()));
    let reads = vault_reads.clone();
    let vault = SecretsVault::in_memory(
        dir.path(),
        clock.clone(),
        Some(Arc::new(move |provider_id| {
            reads.lock().unwrap().push(provider_id.to_owned());
        })),
    );
    let core = Arc::new(
        Core::new_with_endpoints(
            CoreDeps {
                clock: clock.clone(),
                ids: Arc::new(SeqIds::default()),
                data_dir: Arc::new(PathDataDir::new(dir.path())),
                vault,
                platform: SettingsPlatform::Linux,
                events: Arc::new(NoopCoreEvents),
                sleeper: Arc::new(TokioSleeper),
            },
            CoreEndpoints {
                api_base_url_override: Some(provider.origin.clone()),
                token_url_override: Some(format!("{}/token", provider.origin)),
            },
        )
        .unwrap(),
    );
    ProviderHarness {
        dir,
        core,
        clock,
        provider,
        vault_reads,
    }
}

pub fn libre_slice(endpoint: &str) -> Value {
    json!({
        "enabled": true,
        "endpoint": endpoint,
        "apiKey": null,
        "requestTimeoutMs": 15000,
        "allowSelfSignedTls": false,
    })
}

pub fn google_api_key_slice() -> Value {
    json!({
        "enabled": true,
        "authMode": "api-key",
        "projectId": "demo",
        "credentialsJsonPath": "",
        "apiKey": null,
        "edition": "basic",
        "location": null,
        "requestTimeoutMs": 15000,
    })
}

pub fn google_service_account_slice(credentials_path: &str) -> Value {
    json!({
        "enabled": true,
        "authMode": "service-account",
        "projectId": "demo",
        "credentialsJsonPath": credentials_path,
        "apiKey": null,
        "edition": "basic",
        "location": null,
        "requestTimeoutMs": 15000,
    })
}

pub struct ServiceAccountFile {
    pub _dir: tempfile::TempDir,
    pub credentials_path: String,
}

pub fn service_account_file() -> ServiceAccountFile {
    use aws_lc_rs::encoding::AsDer as _;
    use base64::Engine as _;

    let pair = aws_lc_rs::rsa::KeyPair::generate(aws_lc_rs::rsa::KeySize::Rsa2048).unwrap();
    let pkcs8 = pair.as_der().unwrap();
    let encoded = base64::engine::general_purpose::STANDARD.encode(pkcs8.as_ref());
    let mut pem = String::from("-----BEGIN PRIVATE KEY-----\n");
    for chunk in encoded.as_bytes().chunks(64) {
        pem.push_str(std::str::from_utf8(chunk).unwrap());
        pem.push('\n');
    }
    pem.push_str("-----END PRIVATE KEY-----\n");
    let credentials = json!({
        "client_email": "registry-sa@translator-testing.iam.gserviceaccount.com",
        "private_key": pem,
        "project_id": "translator-parity",
    });
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("service-account.json");
    std::fs::write(&path, credentials.to_string()).unwrap();
    ServiceAccountFile {
        _dir: dir,
        credentials_path: path.to_str().unwrap().to_owned(),
    }
}

pub const LIBRE_LANGUAGES: &str = r#"[{"code":"en","name":"English","targets":["es"]},{"code":"es","name":"Spanish","targets":["en"]}]"#;
pub const LIBRE_FRONTEND_DOCUMENTS: &str =
    r#"{"filesTranslation":true,"supportedFilesFormat":[".txt"]}"#;
pub const GOOGLE_LANGUAGES: &str = r#"{"data":{"languages":[{"language":"en","name":"English"},{"language":"es","name":"Spanish"}]}}"#;
pub const TOKEN_OK: &str =
    r#"{"access_token":"fake-token","expires_in":3600,"token_type":"Bearer"}"#;
pub const TRANSLATE_HOLA: &str = r#"{"translatedText":"Hola"}"#;
pub const GOOGLE_TRANSLATE_HOLA: &str = r#"{"data":{"translations":[{"translatedText":"Hola"}]}}"#;

pub fn switch_request(provider_id: &str) -> ProviderSwitchRequest {
    request(json!({ "providerId": provider_id }))
}

pub fn language_request(provider_id: &str) -> LanguageListRequest {
    request(json!({ "providerId": provider_id }))
}

pub fn translate_input(text: &str) -> TranslationInput {
    request(json!({ "text": text, "source": { "mode": "auto" }, "targetLanguage": "es" }))
}

pub fn both_providers(origin: &str) -> Value {
    json!({
        "libretranslate": libre_slice(origin),
        "google": google_api_key_slice(),
    })
}

pub fn queue_libre_connect(harness: &ProviderHarness) {
    harness
        .provider
        .push(fake_provider::Reply::json(200, LIBRE_LANGUAGES));
    harness
        .provider
        .push(fake_provider::Reply::json(200, LIBRE_FRONTEND_DOCUMENTS));
}

pub async fn switch_libre_ok(harness: &ProviderHarness) -> ProviderSwitchResponse {
    queue_libre_connect(harness);
    harness
        .core
        .provider_switch(&switch_request("libretranslate"))
        .await
        .unwrap()
}

pub async fn switch_google_api_key_ok(harness: &ProviderHarness) -> ProviderSwitchResponse {
    harness
        .provider
        .push(fake_provider::Reply::json(200, GOOGLE_LANGUAGES));
    harness
        .core
        .provider_switch(&switch_request("google"))
        .await
        .unwrap()
}

pub fn settings_providers_patch(providers: Value) -> SettingsPatch {
    SettingsPatch {
        app: None,
        providers: Some(providers),
    }
}
