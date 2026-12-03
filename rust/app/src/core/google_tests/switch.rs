use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::http::server::{FakeServer, fake_server};
use crate::http::server_script::ScriptedResponse;
use crate::types::translation::{SourceLanguageSelection, TranslationInput};

use super::{LANGUAGES_OK, build_core, google_api_key_slice, write_settings};

const LIBRE_LANGUAGES: &str = r#"[{"code":"en","name":"English","targets":["es"]},{"code":"es","name":"Spanish","targets":["en"]}]"#;
const LIBRE_FRONTEND_SETTINGS: &str =
    r#"{"filesTranslation":true,"supportedFilesFormat":[".txt"]}"#;
const TRANSLATE_HOLA: &str = r#"{"translatedText":"Hola"}"#;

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

fn stale_input() -> TranslationInput {
    TranslationInput {
        text: "stale".to_owned(),
        source: SourceLanguageSelection::Auto,
        target_language: "es".to_owned(),
        format: None,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn switching_from_libretranslate_to_google_resolves_the_in_flight_translate_as_none() {
    let google = fake_server(vec![]).await;
    let libre = fake_server(vec![]).await;
    let dir = tempfile::tempdir().expect("temp dir");
    write_settings(dir.path(), &google_api_key_slice(), &libre.base_url);
    let core = build_core(dir.path(), &google, Arc::new(Mutex::new(Vec::new())));

    libre.push_response(ScriptedResponse::status(200).json(LIBRE_LANGUAGES));
    libre.push_response(ScriptedResponse::status(200).json(LIBRE_FRONTEND_SETTINGS));
    let response = core
        .provider_switch("libretranslate")
        .await
        .expect("switch");
    assert_eq!(response.error, None);

    libre.push_response(
        ScriptedResponse::status(200)
            .json(TRANSLATE_HOLA)
            .delay(Duration::from_millis(500)),
    );
    let input = stale_input();
    let translating_core = Arc::clone(&core);
    let in_flight = tokio::spawn(async move { translating_core.translate(&input).await });
    wait_request_count(&libre, 3).await;

    google.push_response(ScriptedResponse::status(200).json(LANGUAGES_OK));
    let switched = core.provider_switch("google").await.expect("switch");
    assert_eq!(switched.error, None);

    assert!(in_flight.await.expect("task").expect("translate").is_none());
    assert_eq!(libre.request_count(), 3);
    assert_eq!(google.request_count(), 1);
}
