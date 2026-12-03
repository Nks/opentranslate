use std::path::Path;
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

use crate::core::{Core, CoreDeps};
use crate::deps::{Clock, IdSource, NoopCoreEvents, PathDataDir, TokioSleeper};
use crate::error::CoreError;
use crate::http::server::{FakeServer, fake_server};
use crate::http::server_script::ScriptedResponse;
use crate::secrets::SecretsVault;
use crate::settings::SettingsPlatform;
use crate::types::providers::ProviderSwitchRequest;
use crate::types::translation::TranslationInput;

mod credentials;
mod documents;
mod errors;
mod switch;

const FIXED_NOW_MS: i64 = 1_700_000_000_000;
const LANGUAGES_OK: &str = r#"{"data":{"languages":[{"language":"en","name":"English"},{"language":"es","name":"Spanish"}]}}"#;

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

fn google_api_key_slice() -> Value {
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

fn write_settings(dir: &Path, google_slice: &Value, libre_origin: &str) {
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
            "google": google_slice,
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

fn build_core(dir: &Path, server: &FakeServer, vault_reads: Arc<Mutex<Vec<String>>>) -> Arc<Core> {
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
            Some(server.base_url.clone()),
            Some(server.url_for("/token")),
        )
        .expect("core"),
    )
}

struct GoogleCore {
    dir: tempfile::TempDir,
    core: Arc<Core>,
    server: FakeServer,
    vault_reads: Arc<Mutex<Vec<String>>>,
}

impl GoogleCore {
    fn push(&self, response: ScriptedResponse) {
        self.server.push_response(response);
    }

    fn read_paths(&self) -> Vec<String> {
        self.server
            .requests()
            .iter()
            .map(|request| request.path.clone())
            .collect()
    }

    fn vault_reads(&self) -> Vec<String> {
        self.vault_reads.lock().unwrap().clone()
    }

    async fn switch_google(&self) -> crate::types::providers::ProviderSwitchResponse {
        let request: ProviderSwitchRequest =
            serde_json::from_value(json!({ "providerId": "google" })).expect("request");
        self.core.provider_switch(&request).await.expect("switch")
    }

    async fn switch_google_ok(&self) {
        self.push(ScriptedResponse::status(200).json(LANGUAGES_OK));
        let response = self.switch_google().await;
        assert_eq!(response.error, None);
        assert_eq!(response.languages.len(), 2);
    }

    async fn translate_error(&self, body: ScriptedResponse) -> CoreError {
        self.push(body);
        let input: TranslationInput = serde_json::from_value(json!({
            "text": "hi",
            "source": { "mode": "auto" },
            "targetLanguage": "es",
        }))
        .expect("input");
        self.core.translate(&input).await.unwrap_err()
    }

    async fn detect_error(&self, body: ScriptedResponse) -> CoreError {
        self.push(body);
        self.core.detect("hi".to_owned()).await.unwrap_err()
    }
}

async fn google_core_with(script: Vec<ScriptedResponse>, google_slice: Value) -> GoogleCore {
    let server = fake_server(script).await;
    let dir = tempfile::tempdir().expect("temp dir");
    write_settings(dir.path(), &google_slice, &server.base_url);
    let vault_reads = Arc::new(Mutex::new(Vec::new()));
    let core = build_core(dir.path(), &server, Arc::clone(&vault_reads));
    GoogleCore {
        dir,
        core,
        server,
        vault_reads,
    }
}

async fn google_core(script: Vec<ScriptedResponse>) -> GoogleCore {
    google_core_with(script, google_api_key_slice()).await
}

fn assert_app_error(error: &CoreError, category_id: &str, message: &str) {
    assert_eq!(error.category_id(), category_id);
    assert_eq!(error.error_name(), "AppError");
    assert_eq!(error.parts().message, message);
    assert_eq!(error.parts().app_text, message);
    assert_eq!(error.parts().detail, None);
}
