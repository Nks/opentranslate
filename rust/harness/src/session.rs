#![allow(clippy::module_name_repetitions)]

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use opentranslate_core::core::{Core, CoreDeps};
use opentranslate_core::deps::{DataDir, PathDataDir, TokioSleeper};
use opentranslate_core::error::CoreError;
use opentranslate_core::settings::SettingsPlatform;
use opentranslate_core::{Clock, IdSource, NoopCoreEvents, SecretsVault};
use serde_json::Value;

use crate::calls::{StartedCall, key_of};
use crate::documents_tree;
use crate::dumps::{self, SECRETS_FILE_NAME, SETTINGS_FILE_NAME};
use crate::effects::SharedEffects;
use crate::fake::{FakeOrigin, FakeProvider};
use crate::lines::{
    INVALID_LINE_MESSAGE, NOT_WIRED_MESSAGE, VAULT_AFTER_BOOT_MESSAGE, dump_line, error_line,
    expand_data_token, field, normalized_id, plain_error, read_boolean, read_number, read_string,
};
use crate::quick_translate::QtRuntime;
use crate::seams::{PinnedClock, PinnedIds, Violations};

pub struct Session {
    data_root: PathBuf,
    pub(crate) runtime: Option<tokio::runtime::Runtime>,
    pub(crate) handle: tokio::runtime::Handle,
    pub(crate) core: Option<Arc<Core>>,
    pub(crate) dialog_queue: Arc<Mutex<VecDeque<Option<String>>>>,
    pub(crate) clock: Arc<PinnedClock>,
    pub(crate) ids: Arc<PinnedIds>,
    pub(crate) violations: Arc<Violations>,
    pub(crate) effects: SharedEffects,
    pub(crate) qt: QtRuntime,
    pub(crate) case_platform: SettingsPlatform,
    pub(crate) lines_seen: usize,
    vault_encryption_available: bool,
    pub(crate) origin_state: Arc<FakeOrigin>,
    pub(crate) fake: FakeProvider,
    pub(crate) started: HashMap<u64, StartedCall>,
    _temp_dir: tempfile::TempDir,
}

impl Session {
    /// Builds a session over a fresh temporary data directory, removed with
    /// the session.
    ///
    /// # Errors
    /// The operating system's failure when creating the temporary directory
    /// or the tokio runtime.
    pub fn new() -> Result<Self, std::io::Error> {
        let temp_dir = tempfile::Builder::new()
            .prefix("translator-rn-merge-hprov-harness-")
            .tempdir()?;
        let data_root = temp_dir.path().to_path_buf();
        let violations = Arc::new(Violations::default());
        let origin_state = Arc::new(FakeOrigin::default());
        let effects = SharedEffects::default();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let handle = runtime.handle().clone();
        Ok(Self {
            _temp_dir: temp_dir,
            data_root,
            runtime: Some(runtime),
            handle,
            core: None,
            dialog_queue: Arc::new(Mutex::new(VecDeque::new())),
            clock: Arc::new(PinnedClock::new(Arc::clone(&violations))),
            ids: Arc::new(PinnedIds::new(Arc::clone(&violations))),
            violations,
            effects: effects.clone(),
            qt: QtRuntime::new(&effects),
            case_platform: SettingsPlatform::Linux,
            lines_seen: 0,
            vault_encryption_available: true,
            fake: FakeProvider::new(Arc::clone(&origin_state))?,
            origin_state,
            started: HashMap::new(),
        })
    }

    /// Handles one stdin line; `None` answers with no output line. The
    /// `<data>` token is expanded before parsing, the way the oracle expands
    /// it in `handleLine` (CONTRACT section 9).
    #[must_use]
    pub fn handle_line(&mut self, line: &str) -> Option<String> {
        let expanded = expand_data_token(line, &self.data_root);
        let Ok(request) = serde_json::from_str::<Value>(&expanded) else {
            return Some(plain_error(None, INVALID_LINE_MESSAGE));
        };
        let id_value = normalized_id(field(&request, "id"));
        let id = match &id_value {
            Value::Null => None,
            other => Some(other),
        };
        let Some(type_name) = read_string(field(&request, "t")).map(str::to_owned) else {
            return Some(plain_error(id, INVALID_LINE_MESSAGE));
        };
        let Some(runtime) = self.runtime.take() else {
            return Some(plain_error(id, INVALID_LINE_MESSAGE));
        };
        let response = runtime.block_on(self.dispatch(&request, id, &type_name));
        self.runtime = Some(runtime);
        response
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

    /// The origin of the started fake provider, once the `fake` line has
    /// started one.
    #[must_use]
    pub fn fake_origin(&self) -> Option<String> {
        self.fake.origin()
    }

    pub(crate) fn is_booted(&self) -> bool {
        self.core.is_some()
    }

    async fn dispatch(
        &mut self,
        request: &Value,
        id: Option<&Value>,
        type_name: &str,
    ) -> Option<String> {
        self.lines_seen += 1;
        match type_name {
            "platform" => self.handle_platform_line(request, id),
            "clock" => self.handle_clock(id, field(request, "ms")),
            "uuid" => self.handle_uuid(id, field(request, "value")),
            "dialog" => self.handle_dialog(id, field(request, "path"), field(request, "cancel")),
            "vault_encrypt_available" => self.handle_vault_available(id, field(request, "value")),
            "seed" => self.handle_seed(id, field(request, "name"), field(request, "text")),
            "file" => self.handle_document_file(id, request),
            "service_account" => {
                self.handle_service_account(
                    id,
                    field(request, "name"),
                    field(request, "client_email"),
                )
                .await
            }
            "dump" => Some(self.handle_dump(id, field(request, "what"))),
            "fake" => {
                self.handle_fake(
                    id,
                    field(request, "routes"),
                    field(request, "jwt_public_key"),
                )
                .await
            }
            "call" => {
                let started = self.begin_call(
                    id,
                    read_string(field(request, "channel")),
                    field(request, "args"),
                );
                Some(self.drain(started, id, key_of(id)).await)
            }
            "start" => self.handle_start(request, id),
            "wait" => Some(self.handle_wait(request, id).await),
            "shortcut" | "clipboard" | "key" | "tray_quick_translate" | "settle" => {
                self.handle_quick_translate(request, id, type_name).await
            }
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
            self.push_dialog(Some(path.to_owned()));
            return None;
        }
        if read_boolean(cancel) == Some(true) {
            self.push_dialog(None);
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
            Some("documents") => documents_tree::dump_line_for(&self.data_root, id),
            _ => plain_error(id, NOT_WIRED_MESSAGE),
        }
    }

    fn push_dialog(&mut self, choice: Option<String>) {
        self.dialog_queue
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push_back(choice);
    }

    pub(crate) fn boot(&mut self) -> Result<(), CoreError> {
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
            platform: self.case_platform,
            events: Arc::new(NoopCoreEvents),
            sleeper: Arc::new(TokioSleeper),
        };
        let core = Arc::new(Core::new(deps)?);
        self.qt.install(&core);
        self.core = Some(core);
        Ok(())
    }
}
