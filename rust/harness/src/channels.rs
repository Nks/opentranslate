#![allow(clippy::module_name_repetitions)]

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use opentranslate_core::core::Core;
use opentranslate_core::error::CoreError;
use opentranslate_core::types::history::{
    HistoryAddRequest, HistoryDeleteRequest, HistoryListRequest, HistorySearchRequest,
    HistoryToggleRequest,
};
use opentranslate_core::types::providers::{LanguageListRequest, ProviderSwitchRequest};
use opentranslate_core::types::secrets::{SecretsSetRequest, SecretsTestRequest};
use opentranslate_core::types::settings::SettingsPatch;
use opentranslate_core::types::translation::TranslationInput;
use serde_json::Value;

use crate::lines::{
    NO_PINNED_CLOCK_MESSAGE, NO_PINNED_UUID_MESSAGE, detect_text, json_of, parse_request,
    validated_profile,
};
use crate::seams::{PinnedClock, PinnedIds};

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
    ProvidersList,
    ProviderSwitch,
    LanguageList,
    Translate,
    TranslateCancel,
    Detect,
}

pub(crate) type DialogQueue = Arc<Mutex<VecDeque<Option<String>>>>;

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
        "providers:list" => Some(Channel::ProvidersList),
        "provider:switch" => Some(Channel::ProviderSwitch),
        "language:list" => Some(Channel::LanguageList),
        "translation:translate" => Some(Channel::Translate),
        "translation:cancel" => Some(Channel::TranslateCancel),
        "translation:detect" => Some(Channel::Detect),
        _ => None,
    }
}

pub(crate) fn seam_refusal(
    core: &Core,
    channel: Channel,
    ids: &PinnedIds,
    clock: &PinnedClock,
) -> Option<&'static str> {
    if matches!(channel, Channel::HistoryAdd) && !history_enabled(core) {
        return None;
    }
    channel.missing_pinned_seam(ids, clock)
}

fn history_enabled(core: &Core) -> bool {
    core.settings_get()
        .is_ok_and(|snapshot| snapshot.app.history_enabled)
}

pub(crate) async fn run_channel(
    core: &Core,
    dialog_queue: &DialogQueue,
    channel: Channel,
    args: Option<Value>,
) -> Result<Value, CoreError> {
    match channel {
        Channel::SettingsGet => json_of(core.settings_get()?),
        Channel::SettingsUpdate => {
            let patch: SettingsPatch = parse_request(args.as_ref())?;
            json_of(core.settings_update(&patch)?)
        }
        Channel::SettingsReset => json_of(core.settings_reset()?),
        Channel::SettingsPickFile => {
            let validate = validated_profile(args.as_ref());
            let picked = pop_dialog(dialog_queue);
            json_of(core.pick_credentials_file(picked, validate)?)
        }
        Channel::SecretsSet => {
            let request: SecretsSetRequest = parse_request(args.as_ref())?;
            json_of(core.secrets_set(&request)?)
        }
        Channel::SecretsTest => {
            let request: SecretsTestRequest = parse_request(args.as_ref())?;
            json_of(core.secrets_test(&request)?)
        }
        Channel::HistoryAdd => {
            let request: HistoryAddRequest = parse_request(args.as_ref())?;
            json_of(core.history_add(&request)?)
        }
        Channel::HistoryList => {
            let request: HistoryListRequest = parse_request(args.as_ref())?;
            json_of(core.history_list(&request)?)
        }
        Channel::HistorySearch => {
            let request: HistorySearchRequest = parse_request(args.as_ref())?;
            json_of(core.history_search(&request)?)
        }
        Channel::HistoryDelete => {
            let request: HistoryDeleteRequest = parse_request(args.as_ref())?;
            core.history_delete(&request)?;
            Ok(Value::Null)
        }
        Channel::HistoryClear => {
            core.history_clear()?;
            Ok(Value::Null)
        }
        Channel::HistoryToggle => {
            let request: HistoryToggleRequest = parse_request(args.as_ref())?;
            core.history_toggle(&request)?;
            Ok(Value::Null)
        }
        Channel::ProvidersList => json_of(core.providers_list()),
        Channel::ProviderSwitch => {
            let request: ProviderSwitchRequest = parse_request(args.as_ref())?;
            json_of(core.provider_switch(&request).await?)
        }
        Channel::LanguageList => {
            let request: LanguageListRequest = parse_request(args.as_ref())?;
            json_of(core.language_list(&request).await?)
        }
        Channel::Translate => {
            let input: TranslationInput = parse_request(args.as_ref())?;
            json_of(core.translate(&input).await?)
        }
        Channel::TranslateCancel => {
            core.translate_cancel();
            Ok(Value::Null)
        }
        Channel::Detect => json_of(core.detect(detect_text(args.as_ref())).await?),
    }
}

fn pop_dialog(dialog_queue: &DialogQueue) -> Option<String> {
    dialog_queue
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .pop_front()
        .flatten()
}
