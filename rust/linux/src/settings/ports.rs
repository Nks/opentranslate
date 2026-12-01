use std::cell::RefCell;
use std::collections::HashMap;
#[cfg(test)]
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::Arc;

use opentranslate_core::Core;
use opentranslate_core::CoreError;
#[cfg(test)]
use opentranslate_core::ErrorParts;
use opentranslate_core::types::providers::{
    ProviderDescriptorDto, ProviderSwitchRequest, ProviderSwitchResponse,
};
use opentranslate_core::types::secrets::{
    SecretsSetRequest, SecretsSetResponse, SecretsTestRequest, SecretsTestResponse,
};
use opentranslate_core::types::settings::{
    CredentialProfile, PickFileResponse, SettingsPatch, SettingsSnapshot,
};
use serde_json::json;

use super::serial::SerialQueue;
use crate::bridge::AsyncBridge;

pub type GetDone = Box<dyn FnOnce(Result<SettingsSnapshot, CoreError>)>;
pub type UpdateDone = Box<dyn FnOnce(Result<SettingsSnapshot, CoreError>)>;
pub type ResetDone = Box<dyn FnOnce(Result<SettingsSnapshot, CoreError>)>;
pub type SwitchDone = Box<dyn FnOnce(Result<ProviderSwitchResponse, CoreError>)>;
pub type SecretSetDone = Box<dyn FnOnce(Result<SecretsSetResponse, CoreError>)>;
pub type SecretTestDone = Box<dyn FnOnce(Result<SecretsTestResponse, CoreError>)>;
pub type PickDone = Box<dyn FnOnce(Result<PickFileResponse, CoreError>)>;

pub trait SettingsPort {
    fn providers_list(&self) -> Vec<ProviderDescriptorDto>;
    fn settings_get(&self, done: GetDone);
    fn settings_update(&self, patch: SettingsPatch, done: UpdateDone);
    fn settings_reset(&self, done: ResetDone);
    fn provider_switch(&self, provider_id: String, done: SwitchDone);
    fn secrets_set(&self, provider_id: String, secret: String, done: SecretSetDone);
    fn secrets_test(&self, provider_id: String, done: SecretTestDone);
    fn pick_credentials_file(
        &self,
        file_path: Option<String>,
        validate: Option<CredentialProfile>,
        done: PickDone,
    );
}

pub struct CorePort {
    core: Arc<Core>,
    bridge: Rc<AsyncBridge>,
    settings_writes: Rc<SerialQueue>,
    secret_writes: RefCell<HashMap<String, Rc<SerialQueue>>>,
}

impl CorePort {
    #[must_use]
    pub fn new(core: Arc<Core>, bridge: Rc<AsyncBridge>) -> Self {
        Self {
            core,
            bridge,
            settings_writes: SerialQueue::new(),
            secret_writes: RefCell::new(HashMap::new()),
        }
    }

    fn secret_queue(&self, provider_id: &str) -> Rc<SerialQueue> {
        let mut queues = self.secret_writes.borrow_mut();
        if let Some(queue) = queues.get(provider_id) {
            return Rc::clone(queue);
        }
        let queue = SerialQueue::new();
        queues.insert(provider_id.to_owned(), Rc::clone(&queue));
        queue
    }
}

impl SettingsPort for CorePort {
    fn providers_list(&self) -> Vec<ProviderDescriptorDto> {
        self.core.providers_list()
    }

    fn settings_get(&self, done: GetDone) {
        let core = Arc::clone(&self.core);
        self.bridge.submit(async move { core.settings_get() }, done);
    }

    fn settings_update(&self, patch: SettingsPatch, done: UpdateDone) {
        let queue = Rc::clone(&self.settings_writes);
        let core = Arc::clone(&self.core);
        let bridge = Rc::clone(&self.bridge);
        queue.submit(move |queue| {
            bridge.submit(
                async move { core.settings_update(&patch) },
                move |outcome| {
                    done(outcome);
                    queue.finished();
                },
            );
        });
    }

    fn settings_reset(&self, done: ResetDone) {
        let queue = Rc::clone(&self.settings_writes);
        let core = Arc::clone(&self.core);
        let bridge = Rc::clone(&self.bridge);
        queue.submit(move |queue| {
            bridge.submit(async move { core.settings_reset() }, move |outcome| {
                done(outcome);
                queue.finished();
            });
        });
    }

    fn provider_switch(&self, provider_id: String, done: SwitchDone) {
        let core = Arc::clone(&self.core);
        let request = ProviderSwitchRequest {
            provider_id: Some(json!(provider_id)),
        };
        self.bridge
            .submit(async move { core.provider_switch(&request).await }, done);
    }

    fn secrets_set(&self, provider_id: String, secret: String, done: SecretSetDone) {
        let queue = self.secret_queue(&provider_id);
        let core = Arc::clone(&self.core);
        let bridge = Rc::clone(&self.bridge);
        let request = SecretsSetRequest {
            provider_id: Some(json!(provider_id)),
            secret: Some(json!(secret)),
        };
        queue.submit(move |queue| {
            bridge.submit(async move { core.secrets_set(&request) }, move |outcome| {
                done(outcome);
                queue.finished();
            });
        });
    }

    fn secrets_test(&self, provider_id: String, done: SecretTestDone) {
        let core = Arc::clone(&self.core);
        let request = SecretsTestRequest {
            provider_id: Some(json!(provider_id)),
        };
        self.bridge
            .submit(async move { core.secrets_test(&request) }, done);
    }

    fn pick_credentials_file(
        &self,
        file_path: Option<String>,
        validate: Option<CredentialProfile>,
        done: PickDone,
    ) {
        let core = Arc::clone(&self.core);
        self.bridge.submit(
            async move { core.pick_credentials_file(file_path, validate) },
            done,
        );
    }
}

pub trait SettingsHost {
    fn render(&self);
    fn toast_saved(&self);
    fn toast(&self, text: &str);
    fn toast_failure(&self, description: &str);
    fn reload_main_window(&self);
}

#[cfg(test)]
#[derive(Clone)]
pub struct OutcomeQueue<T> {
    outcomes: RefCell<VecDeque<Result<T, CoreError>>>,
}

#[cfg(test)]
impl<T> Default for OutcomeQueue<T> {
    fn default() -> Self {
        Self {
            outcomes: RefCell::new(VecDeque::new()),
        }
    }
}

#[cfg(test)]
impl<T: Clone> OutcomeQueue<T> {
    #[must_use]
    pub fn new(outcomes: Vec<Result<T, CoreError>>) -> Self {
        Self {
            outcomes: RefCell::new(outcomes.into()),
        }
    }

    pub fn next(&self, exhausted: &str) -> Result<T, CoreError> {
        let mut queue = self.outcomes.borrow_mut();
        match queue.pop_front() {
            Some(outcome) => outcome,
            None => Err(CoreError::InternalAppError(ErrorParts::app(
                "AppError", exhausted,
            ))),
        }
    }
}

#[cfg(test)]
#[derive(Default)]
pub struct FakePort {
    pub descriptors: Vec<ProviderDescriptorDto>,
    pub get_outcome: OutcomeQueue<SettingsSnapshot>,
    pub update_outcomes: OutcomeQueue<SettingsSnapshot>,
    pub reset_outcomes: OutcomeQueue<SettingsSnapshot>,
    pub switch_outcomes: OutcomeQueue<ProviderSwitchResponse>,
    pub secret_set_outcomes: OutcomeQueue<SecretsSetResponse>,
    pub secret_test_outcomes: OutcomeQueue<SecretsTestResponse>,
    pub pick_outcomes: OutcomeQueue<PickFileResponse>,
    pub update_patches: RefCell<Vec<SettingsPatch>>,
    pub reset_calls: RefCell<usize>,
    pub switch_requests: RefCell<Vec<String>>,
    pub secret_set_requests: RefCell<Vec<(String, String)>>,
    pub secret_test_requests: RefCell<Vec<String>>,
    pub pick_requests: RefCell<Vec<(Option<String>, Option<CredentialProfile>)>>,
}

#[cfg(test)]
impl SettingsPort for FakePort {
    fn providers_list(&self) -> Vec<ProviderDescriptorDto> {
        self.descriptors.clone()
    }

    fn settings_get(&self, done: GetDone) {
        done(self.get_outcome.next("fake settings_get exhausted"));
    }

    fn settings_update(&self, patch: SettingsPatch, done: UpdateDone) {
        self.update_patches.borrow_mut().push(patch);
        done(self.update_outcomes.next("fake settings_update exhausted"));
    }

    fn settings_reset(&self, done: ResetDone) {
        *self.reset_calls.borrow_mut() += 1;
        done(self.reset_outcomes.next("fake settings_reset exhausted"));
    }

    fn provider_switch(&self, provider_id: String, done: SwitchDone) {
        self.switch_requests.borrow_mut().push(provider_id);
        done(self.switch_outcomes.next("fake provider_switch exhausted"));
    }

    fn secrets_set(&self, provider_id: String, secret: String, done: SecretSetDone) {
        self.secret_set_requests
            .borrow_mut()
            .push((provider_id, secret));
        done(self.secret_set_outcomes.next("fake secrets_set exhausted"));
    }

    fn secrets_test(&self, provider_id: String, done: SecretTestDone) {
        self.secret_test_requests.borrow_mut().push(provider_id);
        done(
            self.secret_test_outcomes
                .next("fake secrets_test exhausted"),
        );
    }

    fn pick_credentials_file(
        &self,
        file_path: Option<String>,
        validate: Option<CredentialProfile>,
        done: PickDone,
    ) {
        self.pick_requests.borrow_mut().push((file_path, validate));
        done(self.pick_outcomes.next("fake pick exhausted"));
    }
}
