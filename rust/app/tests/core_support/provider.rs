#![allow(dead_code)]

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use opentranslate_core::core::{Core, CoreDeps};
use opentranslate_core::deps::{NoopCoreEvents, PathDataDir, Sleeper, TokioSleeper};
use opentranslate_core::secrets::SecretsVault;
use opentranslate_core::settings::SettingsPlatform;
use opentranslate_core::types::providers::{ProviderSwitchResponse, ProviderValue};
use opentranslate_core::types::settings::{ProviderSettingsPatch, SettingsPatch};
use opentranslate_core::types::translation::{SourceLanguageSelection, TranslationInput};
use serde_json::{Value, json};

use super::fake_provider;
use super::{FixedClock, SeqIds, TempDir, default_file_value};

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
        Core::new(CoreDeps {
            clock: clock.clone(),
            ids: Arc::new(SeqIds::default()),
            data_dir: Arc::new(PathDataDir::new(dir.path())),
            vault,
            platform: SettingsPlatform::Linux,
            events: Arc::new(NoopCoreEvents),
            sleeper: Arc::new(TokioSleeper),
        })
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

pub const LIBRE_LANGUAGES: &str = r#"[{"code":"en","name":"English","targets":["es"]},{"code":"es","name":"Spanish","targets":["en"]}]"#;
pub const LIBRE_FRONTEND_DOCUMENTS: &str =
    r#"{"filesTranslation":true,"supportedFilesFormat":[".txt"]}"#;
pub const TRANSLATE_HOLA: &str = r#"{"translatedText":"Hola"}"#;

pub fn translate_input(text: &str) -> TranslationInput {
    TranslationInput {
        text: text.to_owned(),
        source: SourceLanguageSelection::Auto,
        target_language: "es".to_owned(),
        format: None,
    }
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
        .provider_switch("libretranslate")
        .await
        .unwrap()
}

pub fn libre_closed_patch(endpoint: &str) -> SettingsPatch {
    let mut providers = HashMap::new();
    providers.insert(
        "libretranslate".to_owned(),
        ProviderSettingsPatch {
            values: HashMap::from([
                ("enabled".to_owned(), ProviderValue::from(true)),
                ("endpoint".to_owned(), ProviderValue::text(endpoint)),
                ("apiKey".to_owned(), ProviderValue::Clear),
                (
                    "requestTimeoutMs".to_owned(),
                    ProviderValue::from(15_000_u32),
                ),
                ("allowSelfSignedTls".to_owned(), ProviderValue::from(false)),
            ]),
        },
    );
    SettingsPatch {
        app: None,
        providers,
    }
}
