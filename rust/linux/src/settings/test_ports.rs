use std::cell::RefCell;

use super::ports::{
    FakePort, GetDone, PickDone, ResetDone, SecretSetDone, SecretTestDone, SettingsPort,
    SwitchDone, UpdateDone,
};
use opentranslate_core::types::providers::ProviderDescriptorDto;
use opentranslate_core::types::settings::{CredentialProfile, SettingsPatch};

pub struct HeldUpdatePort {
    pub inner: FakePort,
    pub held_updates: RefCell<Vec<UpdateDone>>,
}

impl Default for HeldUpdatePort {
    fn default() -> Self {
        Self {
            inner: FakePort::default(),
            held_updates: RefCell::new(Vec::new()),
        }
    }
}

impl SettingsPort for HeldUpdatePort {
    fn providers_list(&self) -> Vec<ProviderDescriptorDto> {
        self.inner.providers_list()
    }

    fn settings_get(&self, done: GetDone) {
        self.inner.settings_get(done);
    }

    fn settings_update(&self, patch: SettingsPatch, done: UpdateDone) {
        self.inner.update_patches.borrow_mut().push(patch);
        self.held_updates.borrow_mut().push(done);
    }

    fn settings_reset(&self, done: ResetDone) {
        self.inner.settings_reset(done);
    }

    fn provider_switch(&self, provider_id: String, done: SwitchDone) {
        self.inner.provider_switch(provider_id, done);
    }

    fn secrets_set(&self, provider_id: String, secret: String, done: SecretSetDone) {
        self.inner.secrets_set(provider_id, secret, done);
    }

    fn secrets_test(&self, provider_id: String, done: SecretTestDone) {
        self.inner.secrets_test(provider_id, done);
    }

    fn pick_credentials_file(
        &self,
        file_path: Option<String>,
        validate: Option<CredentialProfile>,
        done: PickDone,
    ) {
        self.inner.pick_credentials_file(file_path, validate, done);
    }
}

pub struct HeldPickPort {
    pub inner: FakePort,
    pub held_pick: RefCell<Option<PickDone>>,
}

impl Default for HeldPickPort {
    fn default() -> Self {
        Self {
            inner: FakePort::default(),
            held_pick: RefCell::new(None),
        }
    }
}

impl SettingsPort for HeldPickPort {
    fn providers_list(&self) -> Vec<ProviderDescriptorDto> {
        self.inner.providers_list()
    }

    fn settings_get(&self, done: GetDone) {
        self.inner.settings_get(done);
    }

    fn settings_update(&self, patch: SettingsPatch, done: UpdateDone) {
        self.inner.settings_update(patch, done);
    }

    fn settings_reset(&self, done: ResetDone) {
        self.inner.settings_reset(done);
    }

    fn provider_switch(&self, provider_id: String, done: SwitchDone) {
        self.inner.provider_switch(provider_id, done);
    }

    fn secrets_set(&self, provider_id: String, secret: String, done: SecretSetDone) {
        self.inner.secrets_set(provider_id, secret, done);
    }

    fn secrets_test(&self, provider_id: String, done: SecretTestDone) {
        self.inner.secrets_test(provider_id, done);
    }

    fn pick_credentials_file(
        &self,
        file_path: Option<String>,
        validate: Option<CredentialProfile>,
        done: PickDone,
    ) {
        self.inner
            .pick_requests
            .borrow_mut()
            .push((file_path, validate));
        *self.held_pick.borrow_mut() = Some(done);
    }
}
