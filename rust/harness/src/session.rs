#![allow(clippy::module_name_repetitions)]

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use opentranslate_core::core::{Core, CoreDeps};
use opentranslate_core::deps::{DataDir, PathDataDir, TokioSleeper};
use opentranslate_core::error::CoreError;
use opentranslate_core::settings::SettingsPlatform;
use opentranslate_core::{Clock, IdSource, NoopCoreEvents, SecretsVault};
use serde_json::Value;

use crate::channels::{Channel, harness_channel, is_oracle_wired};
use crate::dumps::{self, SECRETS_FILE_NAME, SETTINGS_FILE_NAME};
use crate::effects::SharedEffects;
use crate::lines::{
    INVALID_LINE_MESSAGE, NOT_WIRED_MESSAGE, VAULT_AFTER_BOOT_MESSAGE, call_key, dump_line,
    error_line, field, join_lines, library_failure, normalized_id, plain_error, read_boolean,
    read_number, read_string, result_line,
};
use crate::seams::{PinnedClock, PinnedIds, Violations};

struct StartedCall {
    response: String,
}

pub struct Session {
    _temp_dir: tempfile::TempDir,
    data_root: PathBuf,
    pub(crate) core: Option<Core>,
    pub(crate) dialog_queue: VecDeque<Option<String>>,
    clock: Arc<PinnedClock>,
    ids: Arc<PinnedIds>,
    violations: Arc<Violations>,
    effects: SharedEffects,
    vault_encryption_available: bool,
    started: HashMap<u64, StartedCall>,
}

impl Session {
    /// Builds a session over a fresh temporary data directory, removed with
    /// the session.
    ///
    /// # Errors
    /// The operating system's failure when creating the temporary directory.
    pub fn new() -> Result<Self, std::io::Error> {
        let temp_dir = tempfile::Builder::new()
            .prefix("translator-rn-harness-")
            .tempdir()?;
        let data_root = temp_dir.path().to_path_buf();
        let violations = Arc::new(Violations::default());
        Ok(Self {
            _temp_dir: temp_dir,
            data_root,
            core: None,
            dialog_queue: VecDeque::new(),
            clock: Arc::new(PinnedClock::new(Arc::clone(&violations))),
            ids: Arc::new(PinnedIds::new(Arc::clone(&violations))),
            violations,
            effects: SharedEffects::default(),
            vault_encryption_available: true,
            started: HashMap::new(),
        })
    }

    /// Handles one stdin line; `None` answers with no output line.
    #[must_use]
    pub fn handle_line(&mut self, line: &str) -> Option<String> {
        let Ok(request) = serde_json::from_str::<Value>(line) else {
            return Some(plain_error(None, INVALID_LINE_MESSAGE));
        };
        let id_value = normalized_id(field(&request, "id"));
        let id = match &id_value {
            Value::Null => None,
            other => Some(other),
        };
        let Some(type_name) = read_string(field(&request, "t")) else {
            return Some(plain_error(id, INVALID_LINE_MESSAGE));
        };
        self.dispatch(&request, id, type_name)
    }

    /// The vault read lines recorded without a call context, in order.
    #[must_use]
    pub fn take_loose_lines(&self) -> Vec<String> {
        self.effects.take_loose_lines()
    }

    /// The session's temporary data directory root.
    #[must_use]
    pub fn data_root(&self) -> &Path {
        &self.data_root
    }

    fn dispatch(&mut self, request: &Value, id: Option<&Value>, type_name: &str) -> Option<String> {
        match type_name {
            "clock" => self.handle_clock(id, field(request, "ms")),
            "uuid" => self.handle_uuid(id, field(request, "value")),
            "dialog" => self.handle_dialog(id, field(request, "path"), field(request, "cancel")),
            "vault_encrypt_available" => self.handle_vault_available(id, field(request, "value")),
            "seed" => self.handle_seed(id, field(request, "name"), field(request, "text")),
            "dump" => Some(self.handle_dump(id, field(request, "what"))),
            "call" => Some(self.call_channel(
                id,
                read_string(field(request, "channel")),
                field(request, "args"),
            )),
            "start" => self.handle_start(request, id),
            "wait" => Some(self.handle_wait(request, id)),
            _ => Some(plain_error(id, NOT_WIRED_MESSAGE)),
        }
    }

    fn handle_clock(&mut self, id: Option<&Value>, ms: Option<&Value>) -> Option<String> {
        let Some(ms) = read_number(ms) else {
            return Some(plain_error(id, INVALID_LINE_MESSAGE));
        };
        self.clock.pin(ms);
        None
    }

    fn handle_uuid(&mut self, id: Option<&Value>, value: Option<&Value>) -> Option<String> {
        let Some(value) = read_string(value) else {
            return Some(plain_error(id, INVALID_LINE_MESSAGE));
        };
        self.ids.queue_id(value);
        None
    }

    fn handle_dialog(
        &mut self,
        id: Option<&Value>,
        path: Option<&Value>,
        cancel: Option<&Value>,
    ) -> Option<String> {
        if let Some(path) = read_string(path) {
            self.dialog_queue.push_back(Some(path.to_owned()));
            return None;
        }
        if read_boolean(cancel) == Some(true) {
            self.dialog_queue.push_back(None);
            return None;
        }
        Some(plain_error(id, INVALID_LINE_MESSAGE))
    }

    fn handle_vault_available(
        &mut self,
        id: Option<&Value>,
        value: Option<&Value>,
    ) -> Option<String> {
        if self.core.is_some() {
            return Some(plain_error(id, VAULT_AFTER_BOOT_MESSAGE));
        }
        let Some(value) = read_boolean(value) else {
            return Some(plain_error(id, INVALID_LINE_MESSAGE));
        };
        self.vault_encryption_available = value;
        None
    }

    fn handle_start(&mut self, request: &Value, id: Option<&Value>) -> Option<String> {
        let Some(id_number) = read_number(field(request, "id")) else {
            return Some(plain_error(id, INVALID_LINE_MESSAGE));
        };
        if self.started.contains_key(&call_key(id_number)) {
            return Some(plain_error(id, INVALID_LINE_MESSAGE));
        }
        let response = self.call_channel(
            id,
            read_string(field(request, "channel")),
            field(request, "args"),
        );
        self.started
            .insert(call_key(id_number), StartedCall { response });
        None
    }

    fn handle_wait(&mut self, request: &Value, id: Option<&Value>) -> String {
        let Some(id_number) = read_number(field(request, "id")) else {
            return plain_error(id, INVALID_LINE_MESSAGE);
        };
        match self.started.remove(&call_key(id_number)) {
            Some(call) => call.response,
            None => plain_error(id, INVALID_LINE_MESSAGE),
        }
    }

    fn handle_dump(&self, id: Option<&Value>, what: Option<&Value>) -> String {
        match read_string(what) {
            Some(label @ ("settings" | "secrets")) => {
                let name = if label == "settings" {
                    SETTINGS_FILE_NAME
                } else {
                    SECRETS_FILE_NAME
                };
                match dumps::dump_json_file(&self.data_root, name) {
                    Ok(data) => dump_line(id, label, &data),
                    Err(error) => error_line(id, &error),
                }
            }
            Some("history") => match dumps::dump_history(&self.data_root) {
                Ok(data) => dump_line(id, "history", &data),
                Err(error) => error_line(id, &error),
            },
            _ => plain_error(id, NOT_WIRED_MESSAGE),
        }
    }

    fn call_channel(
        &mut self,
        id: Option<&Value>,
        channel_name: Option<&str>,
        args: Option<&Value>,
    ) -> String {
        if !is_oracle_wired(channel_name) {
            return plain_error(id, NOT_WIRED_MESSAGE);
        }
        if let Err(error) = self.boot() {
            return error_line(id, &error);
        }
        let Some(channel) = harness_channel(channel_name) else {
            return plain_error(id, NOT_WIRED_MESSAGE);
        };
        if let Some(message) = self.seam_refusal(channel) {
            return plain_error(id, message);
        }
        self.violations.clear();
        self.effects.begin_call(id);
        let outcome = self.run_channel(channel, args);
        let mut lines = self.effects.take_call_lines();
        let terminal = match self.violations.take() {
            Some(message) => plain_error(id, message),
            None => match outcome {
                Ok(value) => result_line(id, &value),
                Err(error) => error_line(id, &error),
            },
        };
        lines.push(terminal);
        join_lines(&lines)
    }

    fn seam_refusal(&self, channel: Channel) -> Option<&'static str> {
        if matches!(channel, Channel::HistoryAdd) && !self.history_enabled() {
            return None;
        }
        channel.missing_pinned_seam(&self.ids, &self.clock)
    }

    fn history_enabled(&self) -> bool {
        self.core()
            .and_then(Core::settings_get)
            .is_ok_and(|snapshot| snapshot.app.history_enabled)
    }

    fn boot(&mut self) -> Result<(), CoreError> {
        if self.core.is_some() {
            return Ok(());
        }
        let clock: Arc<dyn Clock> = self.clock.clone();
        let ids: Arc<dyn IdSource> = self.ids.clone();
        let data_dir: Arc<dyn DataDir> = Arc::new(PathDataDir::new(&self.data_root));
        let vault = if self.vault_encryption_available {
            SecretsVault::in_memory(
                &self.data_root,
                Arc::clone(&clock),
                Some(self.effects.observer()),
            )
        } else {
            SecretsVault::ephemeral(
                &self.data_root,
                Arc::clone(&clock),
                Some(self.effects.observer()),
            )
        };
        let deps = CoreDeps {
            clock,
            ids,
            data_dir,
            vault,
            platform: SettingsPlatform::Linux,
            events: Arc::new(NoopCoreEvents),
            sleeper: Arc::new(TokioSleeper),
            api_base_url_override: None,
            token_url_override: None,
        };
        self.core = Some(Core::new(deps)?);
        Ok(())
    }

    pub(crate) fn core(&self) -> Result<&Core, CoreError> {
        self.core
            .as_ref()
            .ok_or_else(|| library_failure("Error", NOT_WIRED_MESSAGE))
    }
}
