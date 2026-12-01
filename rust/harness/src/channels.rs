#![allow(clippy::module_name_repetitions)]

use opentranslate_core::error::CoreError;
use opentranslate_core::types::history::{
    HistoryAddRequest, HistoryDeleteRequest, HistoryListRequest, HistorySearchRequest,
    HistoryToggleRequest,
};
use opentranslate_core::types::secrets::{SecretsSetRequest, SecretsTestRequest};
use opentranslate_core::types::settings::{CredentialProfile, SettingsPatch};
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use crate::lines::{NO_PINNED_CLOCK_MESSAGE, NO_PINNED_UUID_MESSAGE, serde_failure};
use crate::seams::{PinnedClock, PinnedIds};
use crate::session::Session;

pub(crate) const ORACLE_WIRED_CHANNELS: [&str; 20] = [
    "app:get-version",
    "app:get-platform",
    "providers:list",
    "provider:switch",
    "settings:get",
    "settings:update",
    "settings:reset",
    "settings:pick-file",
    "secrets:set",
    "secrets:test",
    "translation:translate",
    "translation:cancel",
    "translation:detect",
    "language:list",
    "history:add",
    "history:list",
    "history:search",
    "history:delete",
    "history:clear",
    "history:toggle",
];

const VALIDATED_CREDENTIAL_PROFILE: &str = "google-service-account";

#[derive(Clone, Copy)]
pub(crate) enum Channel {
    SettingsGet,
    SettingsUpdate,
    SettingsReset,
    SettingsPickFile,
    SecretsSet,
    SecretsTest,
    HistoryAdd,
    HistoryList,
    HistorySearch,
    HistoryDelete,
    HistoryClear,
    HistoryToggle,
}

impl Channel {
    pub(crate) fn missing_pinned_seam(
        self,
        ids: &PinnedIds,
        clock: &PinnedClock,
    ) -> Option<&'static str> {
        if !self.reads_uuid() {
            if self.reads_clock() && !clock.is_pinned() {
                return Some(NO_PINNED_CLOCK_MESSAGE);
            }
            return None;
        }
        if !ids.has_queued() {
            return Some(NO_PINNED_UUID_MESSAGE);
        }
        if self.reads_clock() && !clock.is_pinned() {
            ids.take_queued();
            return Some(NO_PINNED_CLOCK_MESSAGE);
        }
        None
    }

    fn reads_uuid(self) -> bool {
        matches!(self, Channel::HistoryAdd)
    }

    fn reads_clock(self) -> bool {
        matches!(self, Channel::HistoryAdd | Channel::SecretsSet)
    }
}

pub(crate) fn is_oracle_wired(name: Option<&str>) -> bool {
    name.is_some_and(|channel| ORACLE_WIRED_CHANNELS.contains(&channel))
}

pub(crate) fn harness_channel(name: Option<&str>) -> Option<Channel> {
    match name? {
        "settings:get" => Some(Channel::SettingsGet),
        "settings:update" => Some(Channel::SettingsUpdate),
        "settings:reset" => Some(Channel::SettingsReset),
        "settings:pick-file" => Some(Channel::SettingsPickFile),
        "secrets:set" => Some(Channel::SecretsSet),
        "secrets:test" => Some(Channel::SecretsTest),
        "history:add" => Some(Channel::HistoryAdd),
        "history:list" => Some(Channel::HistoryList),
        "history:search" => Some(Channel::HistorySearch),
        "history:delete" => Some(Channel::HistoryDelete),
        "history:clear" => Some(Channel::HistoryClear),
        "history:toggle" => Some(Channel::HistoryToggle),
        _ => None,
    }
}

impl Session {
    pub(crate) fn run_channel(
        &mut self,
        channel: Channel,
        args: Option<&Value>,
    ) -> Result<Value, CoreError> {
        match channel {
            Channel::SettingsGet => json_of(self.core()?.settings_get()?),
            Channel::SettingsUpdate => {
                let patch: SettingsPatch = parse_request(args)?;
                json_of(self.core()?.settings_update(&patch)?)
            }
            Channel::SettingsReset => json_of(self.core()?.settings_reset()?),
            Channel::SettingsPickFile => {
                let validate = validated_profile(args);
                let picked = self.dialog_queue.pop_front().flatten();
                json_of(self.core()?.pick_credentials_file(picked, validate)?)
            }
            Channel::SecretsSet => {
                let request: SecretsSetRequest = parse_request(args)?;
                json_of(self.core()?.secrets_set(&request)?)
            }
            Channel::SecretsTest => {
                let request: SecretsTestRequest = parse_request(args)?;
                json_of(self.core()?.secrets_test(&request)?)
            }
            Channel::HistoryAdd => {
                let request: HistoryAddRequest = parse_request(args)?;
                json_of(self.core()?.history_add(&request)?)
            }
            Channel::HistoryList => {
                let request: HistoryListRequest = parse_request(args)?;
                json_of(self.core()?.history_list(&request)?)
            }
            Channel::HistorySearch => {
                let request: HistorySearchRequest = parse_request(args)?;
                json_of(self.core()?.history_search(&request)?)
            }
            Channel::HistoryDelete => {
                let request: HistoryDeleteRequest = parse_request(args)?;
                self.core()?.history_delete(&request)?;
                Ok(Value::Null)
            }
            Channel::HistoryClear => {
                self.core()?.history_clear()?;
                Ok(Value::Null)
            }
            Channel::HistoryToggle => {
                let request: HistoryToggleRequest = parse_request(args)?;
                self.core()?.history_toggle(&request)?;
                Ok(Value::Null)
            }
        }
    }
}

fn validated_profile(args: Option<&Value>) -> Option<CredentialProfile> {
    match args.and_then(|value| crate::lines::field(value, "validate")) {
        Some(Value::String(profile)) if profile == VALIDATED_CREDENTIAL_PROFILE => {
            Some(CredentialProfile::GoogleServiceAccount)
        }
        _ => None,
    }
}

fn parse_request<T>(args: Option<&Value>) -> Result<T, CoreError>
where
    T: DeserializeOwned,
{
    let payload = match args {
        Some(value) if !value.is_null() => value.clone(),
        _ => Value::Object(Map::new()),
    };
    serde_json::from_value(payload).map_err(|error| serde_failure(&error))
}

fn json_of<T: serde::Serialize>(value: T) -> Result<Value, CoreError> {
    serde_json::to_value(value).map_err(|error| serde_failure(&error))
}
