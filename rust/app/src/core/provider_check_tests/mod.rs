use std::path::Path;
use std::sync::PoisonError;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::json;

use crate::core::{Core, CoreDeps};
use crate::deps::{Clock, IdSource, NoopCoreEvents, PathDataDir, TokioSleeper};
use crate::error::CoreError;
use crate::http::server::{FakeServer, fake_server};
use crate::http::server_script::ScriptedResponse;
use crate::secrets::SecretsVault;
use crate::settings::SettingsPlatform;
use crate::types::languages::Language;
use crate::types::providers::{
    LanguageListRequest, ProviderCheckResponse, ProviderSwitchRequest, ProviderSwitchResponse,
};
use crate::types::secrets::SecretsSetRequest;
use crate::types::settings::SettingsPatch;
use crate::types::translation::{TranslationInput, TranslationOutput};

mod answers;
mod early_cache;
mod untouched;

const FIXED_NOW_MS: i64 = 1_700_000_000_000;
const CLOSED_PORT_ENDPOINT: &str = "http://127.0.0.1:9";
const GOOGLE_LANGUAGES: &str = r#"{"data":{"languages":[{"language":"en","name":"English"},{"language":"es","name":"Spanish"}]}}"#;
const GOOGLE_LANGUAGES_WITH_FRENCH: &str = r#"{"data":{"languages":[{"language":"en","name":"English"},{"language":"es","name":"Spanish"},{"language":"fr","name":"French"}]}}"#;
const GOOGLE_TRANSLATE_HOLA: &str = r#"{"data":{"translations":[{"translatedText":"Hola"}]}}"#;
const LIBRE_LANGUAGES: &str = r#"[{"code":"en","name":"English","targets":["es"]},{"code":"es","name":"Spanish","targets":["en"]}]"#;
const LIBRE_FRONTEND_SETTINGS: &str =
    r#"{"filesTranslation":true,"supportedFilesFormat":[".txt"]}"#;
const LIBRE_TRANSLATE_HOLA: &str = r#"{"translatedText":"Hola"}"#;

struct TestClock;

impl Clock for TestClock {
    fn now_ms(&self) -> i64 {
        FIXED_NOW_MS
    }

    fn now_iso(&self) -> String {
        "2023-11-14T22:13:20.000Z".to_owned()
    }
}

struct SeqIds;

impl IdSource for SeqIds {
    fn uuid_v4(&self) -> String {
        "00000001-0000-4000-8000-000000000000".to_owned()
    }
}

fn write_settings(dir: &Path, libre_origin: &str) {
    let file = json!({
        "schemaVersion": 1,
        "app": {
            "launchAtStartup": false,
            "theme": "system",
            "defaultTargetLanguage": null,
            "debounceMs": 350,
            "historyEnabled": true,
            "historyRetentionMode": "forever",
            "showTray": true,
            "closeBehavior": "ask",
            "shortcuts": {
                "quickTranslate": "CommandOrControl+C+C",
                "openMain": "CommandOrControl+Shift+T",
                "quickTranslateEnabled": true
            },
            "advanced": { "requestTimeoutMs": 15000 },
            "activeProvider": {
                "providerId": null,
                "sourceSelection": { "mode": "auto" },
                "targetLanguage": null
            },
            "targetHistory": []
        },
        "providers": {
            "google": {
                "enabled": true,
                "authMode": "api-key",
                "projectId": "demo",
                "credentialsJsonPath": "",
                "apiKey": null,
                "edition": "basic",
                "location": null,
                "requestTimeoutMs": 15000,
            },
            "libretranslate": {
                "enabled": true,
                "endpoint": libre_origin,
                "apiKey": null,
                "requestTimeoutMs": 15000,
                "allowSelfSignedTls": false,
            },
        }
    });
    std::fs::write(dir.join("settings.json"), file.to_string()).expect("write settings");
}

fn build_core(
    dir: &Path,
    google_server: &FakeServer,
    vault_reads: Arc<Mutex<Vec<String>>>,
) -> Arc<Core> {
    let clock: Arc<dyn Clock> = Arc::new(TestClock);
    let reads = vault_reads;
    let vault = SecretsVault::in_memory(
        dir,
        Arc::clone(&clock),
        Some(Arc::new(move |provider_id: &str| {
            reads.lock().unwrap().push(provider_id.to_owned());
        })),
    );
    Arc::new(
        Core::build(
            CoreDeps {
                clock,
                ids: Arc::new(SeqIds),
                data_dir: Arc::new(PathDataDir::new(dir)),
                vault,
                platform: SettingsPlatform::Linux,
                events: Arc::new(NoopCoreEvents),
                sleeper: Arc::new(TokioSleeper),
            },
            Some(google_server.base_url.clone()),
            Some(google_server.url_for("/token")),
        )
        .expect("core"),
    )
}

struct TwoProviders {
    dir: tempfile::TempDir,
    core: Arc<Core>,
    google: FakeServer,
    libre: FakeServer,
    vault_reads: Arc<Mutex<Vec<String>>>,
}

impl TwoProviders {
    async fn new() -> Self {
        let google = fake_server(vec![]).await;
        let libre = fake_server(vec![]).await;
        let dir = tempfile::tempdir().expect("temp dir");
        write_settings(dir.path(), &libre.base_url);
        let vault_reads = Arc::new(Mutex::new(Vec::new()));
        let core = build_core(dir.path(), &google, Arc::clone(&vault_reads));
        Self {
            dir,
            core,
            google,
            libre,
            vault_reads,
        }
    }

    async fn switch_to_google(&self) {
        self.google
            .push_response(ScriptedResponse::status(200).json(GOOGLE_LANGUAGES));
        let response = self.switch("google").await;
        assert_eq!(response.error, None);
        assert_eq!(response.languages.len(), 2);
    }

    async fn switch_to_libre(&self) {
        self.libre
            .push_response(ScriptedResponse::status(200).json(LIBRE_LANGUAGES));
        self.libre
            .push_response(ScriptedResponse::status(200).json(LIBRE_FRONTEND_SETTINGS));
        let response = self.switch("libretranslate").await;
        assert_eq!(response.error, None);
        assert_eq!(response.languages.len(), 2);
    }

    async fn switch(&self, provider_id: &str) -> ProviderSwitchResponse {
        let request: ProviderSwitchRequest =
            serde_json::from_value(json!({ "providerId": provider_id })).expect("request");
        self.core.provider_switch(&request).await.expect("switch")
    }

    async fn switch_error(&self, provider_id: &str) -> CoreError {
        let request: ProviderSwitchRequest =
            serde_json::from_value(json!({ "providerId": provider_id })).expect("request");
        self.core
            .provider_switch(&request)
            .await
            .expect_err("unknown provider ids throw")
    }

    async fn check(&self, provider_id: &str) -> Result<ProviderCheckResponse, CoreError> {
        self.core.provider_check(provider_id).await
    }

    async fn cached_languages(&self, provider_id: &str) -> Vec<Language> {
        let request: LanguageListRequest =
            serde_json::from_value(json!({ "providerId": provider_id })).expect("request");
        self.core
            .language_list(&request)
            .await
            .expect("cached languages")
    }

    fn selection_state(&self) -> String {
        let selection = self
            .core
            .current_selection
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        format!("{selection:?}")
    }

    async fn translate_hola(&self) -> Option<TranslationOutput> {
        let input: TranslationInput = serde_json::from_value(json!({
            "text": "hi",
            "source": { "mode": "auto" },
            "targetLanguage": "es",
        }))
        .expect("input");
        self.core.translate(&input).await.expect("translate")
    }

    fn set_google_secret(&self) {
        let request: SecretsSetRequest = serde_json::from_value(json!({
            "providerId": "google",
            "secret": "google-vault-key",
        }))
        .expect("set request");
        self.core.secrets_set(&request).expect("store secret");
    }

    fn point_libre_at_a_closed_port(&self) {
        let patch: SettingsPatch = serde_json::from_value(json!({
            "providers": { "libretranslate": { "endpoint": CLOSED_PORT_ENDPOINT } },
        }))
        .expect("settings patch");
        self.core.settings_update(&patch).expect("endpoint updated");
    }

    fn google_paths(&self) -> Vec<String> {
        self.google
            .requests()
            .iter()
            .map(|request| request.path.clone())
            .collect()
    }

    fn vault_reads(&self) -> Vec<String> {
        self.vault_reads.lock().unwrap().clone()
    }
}

async fn wait_request_count(server: &FakeServer, count: usize) {
    let outcome = tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            if server.request_count() >= count {
                break;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await;
    assert!(outcome.is_ok(), "server saw {count} requests");
}
