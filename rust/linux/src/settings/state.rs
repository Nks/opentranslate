use std::collections::{HashMap, HashSet};

use opentranslate_core::types::providers::{ProviderDescriptorDto, ProviderValue};
use opentranslate_core::types::settings::{
    AppSettings, GoogleSettings, LibreSettings, ProvidersFile, SettingsSnapshot,
};

pub type ProviderSlice = HashMap<String, ProviderValue>;

#[derive(Clone, Debug, PartialEq)]
pub struct ProviderTestOutcome {
    pub message: String,
    pub healthy: bool,
}

#[derive(Clone, Debug)]
pub struct SettingsState {
    pub descriptors: Vec<ProviderDescriptorDto>,
    pub app: AppSettings,
    pub provider_slices: HashMap<String, ProviderSlice>,
    pub secret_presence: HashMap<String, bool>,
    pub ephemeral_providers: HashSet<String>,
    pub typed_secrets: HashMap<String, String>,
    pub file_errors: HashMap<String, String>,
    pub test_results: HashMap<String, ProviderTestOutcome>,
    pub testing_provider: Option<String>,
    pub picking_field: Option<String>,
    pub read_only_note: Option<String>,
    pub save_error: Option<String>,
    pub loaded: bool,
}

impl SettingsState {
    #[must_use]
    pub fn initial() -> Self {
        Self {
            descriptors: Vec::new(),
            app: AppSettings::default(),
            provider_slices: HashMap::new(),
            secret_presence: HashMap::new(),
            ephemeral_providers: HashSet::new(),
            typed_secrets: HashMap::new(),
            file_errors: HashMap::new(),
            test_results: HashMap::new(),
            testing_provider: None,
            picking_field: None,
            read_only_note: None,
            save_error: None,
            loaded: false,
        }
    }

    #[must_use]
    pub fn slice(&self, provider_id: &str) -> ProviderSlice {
        self.provider_slices
            .get(provider_id)
            .cloned()
            .unwrap_or_default()
    }

    pub fn store_slice(&mut self, provider_id: &str, slice: ProviderSlice) {
        self.provider_slices.insert(provider_id.to_owned(), slice);
    }

    pub fn apply_snapshot(&mut self, snapshot: SettingsSnapshot) {
        self.app = snapshot.app;
        self.provider_slices = slices_of(&snapshot.providers);
        self.typed_secrets.clear();
        self.loaded = true;
    }

    pub fn set_stale(&mut self) {
        self.loaded = false;
        self.typed_secrets.clear();
    }

    pub fn note_secret_set(&mut self, provider_id: &str, ephemeral: bool) {
        if ephemeral {
            self.ephemeral_providers.insert(provider_id.to_owned());
        }
    }

    pub fn set_secret_presence(&mut self, provider_id: &str, present: bool) {
        self.secret_presence.insert(provider_id.to_owned(), present);
    }

    pub fn form_key(provider_id: &str, field_key: &str) -> String {
        format!("{provider_id}.{field_key}")
    }

    pub fn typed_secret(&self, provider_id: &str, field_key: &str) -> &str {
        self.typed_secrets
            .get(&Self::form_key(provider_id, field_key))
            .map_or("", String::as_str)
    }

    pub fn set_typed_secret(&mut self, provider_id: &str, field_key: &str, text: &str) {
        self.typed_secrets
            .insert(Self::form_key(provider_id, field_key), text.to_owned());
    }

    pub fn file_error(&self, provider_id: &str, field_key: &str) -> Option<&String> {
        self.file_errors
            .get(&Self::form_key(provider_id, field_key))
    }

    pub fn set_file_error(&mut self, provider_id: &str, field_key: &str, error: Option<String>) {
        let key = Self::form_key(provider_id, field_key);
        match error {
            Some(text) => {
                self.file_errors.insert(key, text);
            }
            None => {
                self.file_errors.remove(&key);
            }
        }
    }

    pub fn any_pick_in_flight(&self) -> bool {
        self.picking_field.is_some()
    }

    #[must_use]
    pub fn is_picking(&self, provider_id: &str, field_key: &str) -> bool {
        self.picking_field.as_deref() == Some(Self::form_key(provider_id, field_key).as_str())
    }

    pub fn start_pick(&mut self, provider_id: &str, field_key: &str) {
        self.picking_field = Some(Self::form_key(provider_id, field_key));
    }

    pub fn end_pick(&mut self) {
        self.picking_field = None;
    }

    pub fn is_testing(&self, provider_id: &str) -> bool {
        self.testing_provider.as_deref() == Some(provider_id)
    }

    pub fn start_test(&mut self, provider_id: &str) {
        self.testing_provider = Some(provider_id.to_owned());
        self.test_results.remove(provider_id);
    }

    pub fn finish_test(&mut self, provider_id: &str, outcome: ProviderTestOutcome) {
        self.testing_provider = None;
        self.test_results.insert(provider_id.to_owned(), outcome);
    }

    pub fn note_read_only(&mut self, note: &str) {
        self.read_only_note = Some(note.to_owned());
    }

    pub fn clear_read_only(&mut self) {
        self.read_only_note = None;
    }

    pub fn note_save_error(&mut self, note: &str) {
        self.save_error = Some(note.to_owned());
    }

    pub fn clear_save_error(&mut self) {
        self.save_error = None;
    }
}

#[must_use]
pub fn slices_of(providers: &ProvidersFile) -> HashMap<String, ProviderSlice> {
    HashMap::from([
        ("google".to_owned(), google_slice(&providers.google)),
        (
            "libretranslate".to_owned(),
            libre_slice(&providers.libretranslate),
        ),
    ])
}

fn google_slice(google: &GoogleSettings) -> ProviderSlice {
    let mut slice = ProviderSlice::new();
    slice.insert("enabled".to_owned(), ProviderValue::from(google.enabled));
    slice.insert(
        "authMode".to_owned(),
        ProviderValue::text(google.auth_mode.as_str()),
    );
    slice.insert(
        "projectId".to_owned(),
        ProviderValue::text(&google.project_id),
    );
    slice.insert(
        "credentialsJsonPath".to_owned(),
        ProviderValue::text(&google.credentials_json_path),
    );
    slice.insert(
        "edition".to_owned(),
        ProviderValue::text(google.edition.as_str()),
    );
    if let Some(location) = &google.location {
        slice.insert("location".to_owned(), ProviderValue::text(location));
    }
    slice.insert(
        "requestTimeoutMs".to_owned(),
        ProviderValue::from(google.request_timeout_ms),
    );
    slice
}

fn libre_slice(libre: &LibreSettings) -> ProviderSlice {
    let mut slice = ProviderSlice::new();
    slice.insert("enabled".to_owned(), ProviderValue::from(libre.enabled));
    slice.insert("endpoint".to_owned(), ProviderValue::text(&libre.endpoint));
    slice.insert(
        "requestTimeoutMs".to_owned(),
        ProviderValue::from(libre.request_timeout_ms),
    );
    slice.insert(
        "allowSelfSignedTls".to_owned(),
        ProviderValue::from(libre.allow_self_signed_tls),
    );
    slice
}

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;
