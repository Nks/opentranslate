use std::cell::RefCell;
use std::rc::Rc;

use super::flow::SettingsSession;
use super::ports::{FakePort, SettingsHost, SettingsPort};
use super::state::SettingsState;
pub use super::test_ports::{HeldPickPort, HeldUpdatePort};

use opentranslate_core::types::languages::Language;
use opentranslate_core::types::providers::{
    ProviderCapabilities, ProviderDescriptorDto, ProviderSwitchResponse, Selection,
};
use opentranslate_core::types::secrets::{SecretsSetResponse, SecretsTestResponse};
use opentranslate_core::types::settings::{PickFileResponse, PickFileValidation, SettingsSnapshot};
use opentranslate_core::types::translation::SourceLanguageSelection;
use opentranslate_core::{CoreError, ErrorParts};
use serde_json::{Map, json};

use super::state::default_app_settings;

#[must_use]
pub fn app_error(message: &str) -> CoreError {
    CoreError::InternalAppError(ErrorParts::app("AppError", message))
}

#[must_use]
pub fn unknown_error(message: &str) -> CoreError {
    CoreError::Unknown(ErrorParts::app("Error", message))
}

#[must_use]
pub fn google_descriptor() -> ProviderDescriptorDto {
    serde_json::from_value(json!({
        "id": "google",
        "displayName": "Google Cloud Translation",
        "description": "Official Google Cloud Translation API.",
        "settingsFields": [
            { "key": "enabled", "label": "Enable Google Cloud Translation", "type": "boolean", "required": false, "group": "general" },
            { "key": "authMode", "label": "Authentication", "type": "enum", "enumOptions": [ { "value": "service-account", "label": "Service account JSON" }, { "value": "api-key", "label": "API key (Basic / v2 only)" } ], "required": true, "group": "general" },
            { "key": "projectId", "label": "Google Cloud project ID", "type": "string", "required": true, "group": "general", "placeholder": "my-gcp-project" },
            { "key": "credentialsJsonPath", "label": "Service account credentials (JSON file)", "type": "file-path", "required": true, "group": "general", "dependsOn": { "key": "authMode", "equals": "service-account" }, "validate": "google-service-account" },
            { "key": "edition", "label": "API edition", "type": "enum", "enumOptions": [ { "value": "basic", "label": "Basic (v2)" }, { "value": "advanced", "label": "Advanced" } ], "required": true, "group": "general", "dependsOn": { "key": "authMode", "equals": "service-account" } },
            { "key": "location", "label": "Location (Advanced only)", "type": "string", "required": false, "group": "general", "dependsOn": { "key": "edition", "equals": "advanced" } },
            { "key": "requestTimeoutMs", "label": "Request timeout (milliseconds)", "type": "number", "required": true, "group": "advanced" }
        ],
        "secretFields": [ { "key": "apiKey", "label": "Google Cloud API key", "placeholder": "AIza\u{2026}", "required": false } ]
    }))
    .expect("fixture descriptor")
}

#[must_use]
pub fn libretranslate_descriptor() -> ProviderDescriptorDto {
    serde_json::from_value(json!({
        "id": "libretranslate",
        "displayName": "LibreTranslate",
        "description": "Open-source translation API.",
        "settingsFields": [
            { "key": "enabled", "label": "Enable LibreTranslate", "type": "boolean", "required": false, "group": "general" },
            { "key": "endpoint", "label": "Endpoint URL", "type": "url", "required": true, "group": "general", "placeholder": "https://libretranslate.com" },
            { "key": "requestTimeoutMs", "label": "Request timeout (milliseconds)", "type": "number", "required": true, "group": "advanced" },
            { "key": "allowSelfSignedTls", "label": "Allow self-signed TLS certificates", "type": "boolean", "required": false, "group": "advanced" }
        ],
        "secretFields": [ { "key": "apiKey", "label": "API key", "placeholder": "Leave empty for anonymous access", "required": false } ]
    }))
    .expect("fixture descriptor")
}

#[must_use]
pub fn snapshot_with_active(active: Option<&str>) -> SettingsSnapshot {
    let mut app = default_app_settings();
    app.active_provider.provider_id = active.map(str::to_owned);
    SettingsSnapshot {
        app,
        providers: Map::new(),
    }
}

#[must_use]
pub fn saved_snapshot() -> SettingsSnapshot {
    snapshot_with_active(None)
}

#[must_use]
pub fn switch_response(language_count: usize, error: Option<&str>) -> ProviderSwitchResponse {
    ProviderSwitchResponse {
        languages: (0..language_count)
            .map(|index| Language {
                code: format!("l{index}"),
                name: format!("Language {index}"),
                provider_code: format!("l{index}"),
                supports_source: true,
                supports_target: true,
            })
            .collect(),
        capabilities: ProviderCapabilities {
            text_translation: true,
            language_detection: true,
            supported_languages_discovery: true,
            document_translation: false,
        },
        selection: Selection {
            source: SourceLanguageSelection::Auto,
            target: None,
        },
        error: error.map(str::to_owned),
    }
}

#[must_use]
pub fn secret_set_response(ephemeral: bool) -> SecretsSetResponse {
    SecretsSetResponse {
        stored: true,
        ephemeral,
    }
}

#[must_use]
pub fn secret_test_response(present: bool) -> SecretsTestResponse {
    SecretsTestResponse {
        present,
        last_updated: None,
    }
}

#[must_use]
pub fn pick_response(file_path: &str, validation: Option<PickFileValidation>) -> PickFileResponse {
    PickFileResponse {
        file_path: Some(file_path.to_owned()),
        validation,
    }
}

#[must_use]
pub fn write_block_error() -> CoreError {
    CoreError::InternalAppError(ErrorParts::app(
        "AppError",
        "Settings can't be saved: the settings file could not be read. /data/settings.json: PermissionDenied",
    ))
}

#[must_use]
pub fn string(value: &str) -> serde_json::Value {
    serde_json::Value::String(value.to_owned())
}

#[derive(Default)]
pub struct RecordingHost {
    pub events: RefCell<Vec<String>>,
}

impl RecordingHost {
    #[must_use]
    pub fn take(&self) -> Vec<String> {
        std::mem::take(&mut *self.events.borrow_mut())
    }

    pub fn has_failure(&self) -> bool {
        self.events
            .borrow()
            .iter()
            .any(|event| event.starts_with("failure:"))
    }
}

impl SettingsHost for RecordingHost {
    fn render(&self) {
        self.events.borrow_mut().push("render".to_owned());
    }

    fn toast_saved(&self) {
        self.events.borrow_mut().push("saved".to_owned());
    }

    fn toast(&self, text: &str) {
        self.events.borrow_mut().push(format!("toast:{text}"));
    }

    fn toast_failure(&self, description: &str) {
        self.events
            .borrow_mut()
            .push(format!("failure:{description}"));
    }

    fn reload_main_window(&self) {
        self.events.borrow_mut().push("reload".to_owned());
    }
}

pub struct Harness {
    pub session: Rc<SettingsSession>,
    pub state: Rc<RefCell<SettingsState>>,
    pub host: Rc<RecordingHost>,
    pub port: Rc<FakePort>,
}

#[must_use]
pub fn harness(port: FakePort) -> Harness {
    let state = Rc::new(RefCell::new(SettingsState::initial()));
    let host = Rc::new(RecordingHost::default());
    let port = Rc::new(port);
    let session = SettingsSession::new(
        Rc::clone(&port) as Rc<dyn SettingsPort>,
        Rc::clone(&state),
        Rc::clone(&host) as Rc<dyn SettingsHost>,
    );
    Harness {
        session,
        state,
        host,
        port,
    }
}

#[must_use]
pub fn session_with_port(
    port: Rc<dyn SettingsPort>,
) -> (
    Rc<SettingsSession>,
    Rc<RefCell<SettingsState>>,
    Rc<RecordingHost>,
) {
    let state = Rc::new(RefCell::new(SettingsState::initial()));
    let host = Rc::new(RecordingHost::default());
    let session = SettingsSession::new(
        port,
        Rc::clone(&state),
        Rc::clone(&host) as Rc<dyn SettingsHost>,
    );
    (session, state, host)
}
