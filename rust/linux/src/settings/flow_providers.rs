use std::rc::Rc;

use opentranslate_core::types::providers::ProviderDescriptorDto;
use opentranslate_core::types::settings::{CredentialProfile, PickFileValidation, SettingsPatch};
use serde_json::{Map, Value};

use super::copy;
use super::flow::SettingsSession;
use super::state::SettingsState;

impl SettingsSession {
    pub fn change_provider_field(self: &Rc<Self>, provider_id: &str, key: &str, value: Value) {
        let posts_change = {
            let mut state = self.state.borrow_mut();
            let mut slice = state.slice(provider_id);
            super::slices::set_slice_value(&mut slice, key, value.clone());
            state.store_slice(provider_id, slice);
            let is_active = state
                .active_provider_id()
                .is_some_and(|active| active == provider_id);
            is_active || key == "enabled"
        };
        let reapply = self
            .state
            .borrow()
            .active_provider_id()
            .is_some_and(|active| active == provider_id)
            .then(|| provider_id.to_owned());
        let mut field_patch = Map::new();
        field_patch.insert(key.to_owned(), value);
        let mut provider_patch = Map::new();
        provider_patch.insert(provider_id.to_owned(), Value::Object(field_patch));
        let patch = SettingsPatch {
            app: None,
            providers: Some(Value::Object(provider_patch)),
        };
        self.submit_update(patch, posts_change, reapply);
    }

    pub fn change_secret(self: &Rc<Self>, provider_id: &str, field_key: &str, text: &str) {
        self.state
            .borrow_mut()
            .set_typed_secret(provider_id, field_key, text);
        let provider_id = provider_id.to_owned();
        let session = Rc::clone(self);
        let observed_provider = provider_id.clone();
        self.port.secrets_set(
            provider_id,
            text.to_owned(),
            Box::new(move |outcome| {
                match outcome {
                    Ok(response) => session
                        .state
                        .borrow_mut()
                        .note_secret_set(&observed_provider, response.ephemeral),
                    Err(error) => session.report_failure(&error),
                }
                session.host.render();
            }),
        );
    }

    pub fn test_connection(self: &Rc<Self>, provider_id: &str) {
        self.state.borrow_mut().start_test(provider_id);
        self.host.render();
        let provider_id = provider_id.to_owned();
        let session = Rc::clone(self);
        let observed_provider = provider_id.clone();
        self.port.provider_switch(
            provider_id,
            Box::new(move |outcome| {
                let result = match outcome {
                    Ok(response) => response
                        .error
                        .unwrap_or_else(|| copy::test_result_ok(response.languages.len())),
                    Err(error) => error.parts().message.clone(),
                };
                session
                    .state
                    .borrow_mut()
                    .finish_test(&observed_provider, result);
                session.host.render();
            }),
        );
    }

    pub fn begin_pick(self: &Rc<Self>, provider_id: &str, field_key: &str) -> bool {
        let mut state = self.state.borrow_mut();
        if state.any_pick_in_flight() {
            return false;
        }
        state.start_pick(provider_id, field_key);
        true
    }

    pub fn finish_pick(
        self: &Rc<Self>,
        provider_id: &str,
        field_key: &str,
        picked_path: Option<String>,
    ) {
        let Some(picked_path) = picked_path else {
            self.state.borrow_mut().end_pick();
            self.host.render();
            return;
        };
        let validate = credential_profile(&self.state.borrow(), provider_id, field_key);
        let provider_id = provider_id.to_owned();
        let field_key = field_key.to_owned();
        let session = Rc::clone(self);
        self.port.pick_credentials_file(
            Some(picked_path),
            validate,
            Box::new(move |outcome| {
                session.state.borrow_mut().end_pick();
                match outcome {
                    Ok(response) => {
                        if let Some(file_path) = response.file_path {
                            session.apply_pick(
                                &provider_id,
                                &field_key,
                                file_path,
                                response.validation,
                            );
                        }
                    }
                    Err(error) => session.report_failure(&error),
                }
                session.host.render();
            }),
        );
    }

    fn apply_pick(
        self: &Rc<Self>,
        provider_id: &str,
        field_key: &str,
        file_path: String,
        validation: Option<PickFileValidation>,
    ) {
        let accepted = match validation {
            None => true,
            Some(validation) if validation.ok => true,
            Some(validation) => {
                let error = validation
                    .error
                    .unwrap_or_else(|| copy::FILE_VALIDATION_FAILED.to_owned());
                self.state
                    .borrow_mut()
                    .set_file_error(provider_id, field_key, Some(error));
                false
            }
        };
        if accepted {
            self.state
                .borrow_mut()
                .set_file_error(provider_id, field_key, None);
            self.change_provider_field(provider_id, field_key, Value::String(file_path));
        }
    }

    pub(super) fn reapply_provider(self: &Rc<Self>, provider_id: &str) {
        let session = Rc::clone(self);
        self.port.provider_switch(
            provider_id.to_owned(),
            Box::new(move |outcome| {
                if let Err(error) = outcome {
                    session.report_failure(&error);
                }
            }),
        );
    }
}

fn credential_profile(
    state: &SettingsState,
    provider_id: &str,
    field_key: &str,
) -> Option<CredentialProfile> {
    state
        .descriptors
        .iter()
        .find(|descriptor| descriptor.id == provider_id)
        .and_then(|descriptor: &ProviderDescriptorDto| {
            descriptor
                .settings_fields
                .iter()
                .find(|field| field.key == field_key)
        })
        .and_then(|field| field.validate)
}

#[cfg(test)]
#[path = "flow_providers_tests.rs"]
mod tests;
