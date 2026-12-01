#![allow(clippy::module_name_repetitions)]

use std::sync::Arc;

use opentranslate_core::core::{Core, ParityContext, with_parity_call};
use opentranslate_core::error::CoreError;
use opentranslate_core::types::settings::SettingsPatch;
use serde_json::{Value, json};
use tokio::task::JoinHandle;

use crate::call_context::{CallRef, call_ref_of, with_call};
use crate::channels::{
    Channel, DialogQueue, harness_channel, is_oracle_wired, run_channel, seam_refusal,
};
use crate::effects::SharedEffects;
use crate::lines::{
    INVALID_LINE_MESSAGE, NOT_WIRED_MESSAGE, call_key, error_line, field, join_lines,
    library_failure, plain_error, read_number, read_string, result_line,
};
use crate::seams::{PinnedClock, PinnedIds, Violations};
use crate::session::Session;

const LIBRETRANSLATE_PROVIDER_ID: &str = "libretranslate";

pub(crate) struct CallContext {
    pub(crate) core: Arc<Core>,
    pub(crate) clock: Arc<PinnedClock>,
    pub(crate) ids: Arc<PinnedIds>,
    pub(crate) violations: Arc<Violations>,
    pub(crate) effects: SharedEffects,
    pub(crate) dialog_queue: DialogQueue,
}

pub(crate) struct CallOutcome {
    pub(crate) effects: Vec<String>,
    pub(crate) terminal: String,
}

pub(crate) enum StartedCall {
    Ready { response: String },
    Running { task: JoinHandle<CallOutcome> },
}

impl StartedCall {
    pub(crate) fn not_wired(id: Option<&Value>) -> Self {
        Self::Ready {
            response: plain_error(id, NOT_WIRED_MESSAGE),
        }
    }

    pub(crate) fn failed(id: Option<&Value>, error: &CoreError) -> Self {
        Self::Ready {
            response: error_line(id, error),
        }
    }

    pub(crate) fn spawn(
        handle: &tokio::runtime::Handle,
        context: Arc<CallContext>,
        parity: Arc<ParityContext>,
        call: Option<CallRef>,
        channel: Channel,
        id: Option<Value>,
        args: Option<Value>,
    ) -> Self {
        let key = call.as_ref().map(|call_ref| call_ref.key);
        Self::Running {
            task: handle.spawn(with_parity_call(
                parity,
                with_call(call, async move {
                    context.violations.begin(key);
                    let outcome = if let Some(message) =
                        seam_refusal(&context.core, channel, &context.ids, &context.clock)
                    {
                        Ok(plain_error(id.as_ref(), message))
                    } else {
                        run_channel(
                            &context.core,
                            &context.dialog_queue,
                            &context.effects,
                            channel,
                            args,
                        )
                        .await
                        .map(|value| result_line(id.as_ref(), &value))
                        .map_err(|error| error_line(id.as_ref(), &error))
                    };
                    let terminal = match (context.violations.take(key), outcome) {
                        (Some(message), _) => plain_error(id.as_ref(), message),
                        (None, Ok(line) | Err(line)) => line,
                    };
                    CallOutcome {
                        effects: context.effects.take_call_lines(key),
                        terminal,
                    }
                }),
            )),
        }
    }
}

impl Session {
    pub(crate) fn handle_start(&mut self, request: &Value, id: Option<&Value>) -> Option<String> {
        let Some(id_number) = read_number(field(request, "id")) else {
            return Some(plain_error(id, INVALID_LINE_MESSAGE));
        };
        let key = call_key(id_number);
        if self.started.contains_key(&key) {
            return Some(plain_error(id, INVALID_LINE_MESSAGE));
        }
        let started = self.begin_call(
            id,
            read_string(field(request, "channel")),
            field(request, "args"),
        );
        self.started.insert(key, started);
        None
    }

    pub(crate) async fn handle_wait(&mut self, request: &Value, id: Option<&Value>) -> String {
        let Some(id_number) = read_number(field(request, "id")) else {
            return plain_error(id, INVALID_LINE_MESSAGE);
        };
        let key = call_key(id_number);
        match self.started.remove(&key) {
            Some(started) => self.drain(started, id, Some(key)).await,
            None => plain_error(id, INVALID_LINE_MESSAGE),
        }
    }

    pub(crate) async fn handle_fake(
        &mut self,
        id: Option<&Value>,
        routes: Option<&Value>,
        jwt_public_key: Option<&Value>,
    ) -> Option<String> {
        let origin = match self.fake.apply_routes(routes, jwt_public_key).await {
            Ok(origin) => origin,
            Err(error) => return Some(error_line(id, &error)),
        };
        if let Err(error) = self.boot() {
            return Some(error_line(id, &error));
        }
        let patch = SettingsPatch {
            app: None,
            providers: Some(json!({
                LIBRETRANSLATE_PROVIDER_ID: { "endpoint": origin },
            })),
        };
        let Some(core) = self.core.as_ref() else {
            return Some(error_line(id, &library_failure("Error", NOT_WIRED_MESSAGE)));
        };
        match core.settings_update(&patch) {
            Ok(_) => None,
            Err(error) => Some(error_line(id, &error)),
        }
    }

    pub(crate) fn begin_call(
        &mut self,
        id: Option<&Value>,
        channel_name: Option<&str>,
        args: Option<&Value>,
    ) -> StartedCall {
        if !is_oracle_wired(channel_name) {
            return StartedCall::not_wired(id);
        }
        if let Err(error) = self.boot() {
            return StartedCall::failed(id, &error);
        }
        let Some(channel) = harness_channel(channel_name) else {
            return StartedCall::not_wired(id);
        };
        let Some(core) = self.core.clone() else {
            return StartedCall::failed(id, &library_failure("Error", NOT_WIRED_MESSAGE));
        };
        let context = Arc::new(CallContext {
            core,
            clock: Arc::clone(&self.clock),
            ids: Arc::clone(&self.ids),
            violations: Arc::clone(&self.violations),
            effects: self.effects.clone(),
            dialog_queue: Arc::clone(&self.dialog_queue),
        });
        let call = call_ref_of(id);
        let origin_state = Arc::clone(&self.origin_state);
        let parity = Arc::new(ParityContext {
            call_id: call.as_ref().map(|call_ref| call_ref.id_text.clone()),
            fake_origin: Arc::new(move || origin_state.current()),
        });
        StartedCall::spawn(
            &self.handle,
            context,
            parity,
            call,
            channel,
            id.cloned(),
            args.cloned(),
        )
    }

    pub(crate) async fn drain(
        &mut self,
        started: StartedCall,
        id: Option<&Value>,
        key: Option<u64>,
    ) -> String {
        let (mut lines, terminal) = match started {
            StartedCall::Ready { response } => (Vec::new(), response),
            StartedCall::Running { task } => match task.await {
                Ok(CallOutcome { effects, terminal }) => (effects, terminal),
                Err(error) => (
                    self.effects.take_call_lines(key),
                    error_line(id, &library_failure("Error", &error.to_string())),
                ),
            },
        };
        match self.fake.take_http_effect_lines(key, id).await {
            Err(error) => error_line(id, &error),
            Ok(http_lines) => {
                lines.extend(http_lines);
                lines.push(terminal);
                join_lines(&lines)
            }
        }
    }
}

pub(crate) fn key_of(id: Option<&Value>) -> Option<u64> {
    call_ref_of(id).map(|call: CallRef| call.key)
}
