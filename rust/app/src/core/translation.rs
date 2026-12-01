//! The `translation:translate`, `translation:cancel` and `translation:detect`
//! channels and the latest-wins sequencing of
//! `electron/services/translation/orchestrator.ts`, ported per
//! `rust/research/ipc-translation.md` 2.3 to 2.5 and `rust/CONTRACT.md`
//! section 5. A cancel or a newer translate only marks the running request
//! stale: the provider request still runs to completion and its result
//! resolves `None` (ADR-012; aborting the socket is a separate recorded fix).

use std::sync::Arc;
use std::sync::MutexGuard;
use std::sync::PoisonError;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;

use serde_json::Value;

use crate::core::Core;
use crate::error::CoreError;
use crate::error::ErrorCategory;
use crate::http::app_message_error;
use crate::providers::{ProviderTranslationInput, TranslationProvider};
use crate::types::js_template_string;
use crate::types::translation::{
    LanguageDetectionResult, SourceLanguageSelection, TranslationInput, TranslationOutput,
};

const NO_ADAPTER_TRANSLATE: &str =
    "no active provider adapter \u{2014} call setAdapter before translate";
const NO_ADAPTER_DETECT: &str = "no active provider adapter \u{2014} call setAdapter before detect";

pub(crate) struct Controller {
    pub(crate) sequence: u64,
    pub(crate) aborted: Arc<AtomicBool>,
}

impl Core {
    /// `translation:translate`: latest-wins. A translate superseded by a newer
    /// one, or cancelled through `translate_cancel` while in flight, resolves
    /// `None` after its provider request still completes; nothing is aborted
    /// on the socket.
    ///
    /// # Errors
    /// `internal_app_error` when no provider has been switched to yet; every
    /// adapter error unchanged, unless the request was already superseded.
    pub async fn translate(
        &self,
        input: &TranslationInput,
    ) -> Result<Option<TranslationOutput>, CoreError> {
        let Some(adapter) = self.current_adapter() else {
            return Err(app_message_error(
                ErrorCategory::InternalAppError,
                NO_ADAPTER_TRANSLATE,
            ));
        };
        let controller = self.begin_translation();
        let outcome = adapter.translate_text(provider_input(input)).await;
        let superseded = self.translation_is_stale(controller.sequence, &controller.aborted);
        self.forget_current_controller(controller.sequence);
        match outcome {
            _ if superseded => Ok(None),
            Ok(output) => Ok(Some(output)),
            Err(error) => Err(error),
        }
    }

    /// `translation:cancel`: marks the in-flight translate stale and forgets
    /// it; the abandoned request still completes and resolves `None`. Idle is
    /// a no-op that never fails.
    pub fn translate_cancel(&self) {
        self.abort_current_controller();
    }

    /// `translation:detect`: one detection on the active adapter. Detects are
    /// not sequenced and not cancellable; overlapping detects all complete.
    ///
    /// # Errors
    /// `internal_app_error` when no provider has been switched to yet; every
    /// adapter error unchanged.
    pub async fn detect(&self, text: String) -> Result<LanguageDetectionResult, CoreError> {
        let Some(adapter) = self.current_adapter() else {
            return Err(app_message_error(
                ErrorCategory::InternalAppError,
                NO_ADAPTER_DETECT,
            ));
        };
        adapter.detect_language(&text).await
    }

    pub(crate) fn current_adapter(&self) -> Option<Arc<dyn TranslationProvider>> {
        self.lock_active_adapter().clone()
    }

    pub(crate) fn install_adapter(&self, adapter: Arc<dyn TranslationProvider>) {
        self.abort_current_controller();
        *self.lock_active_adapter() = Some(adapter);
    }

    pub(crate) fn abort_current_controller(&self) {
        if let Some(controller) = self.lock_controllers().take() {
            controller.aborted.store(true, Ordering::SeqCst);
        }
    }

    fn begin_translation(&self) -> Controller {
        self.abort_current_controller();
        let sequence = self.translate_sequence.fetch_add(1, Ordering::SeqCst) + 1;
        let aborted = Arc::new(AtomicBool::new(false));
        *self.lock_controllers() = Some(Controller {
            sequence,
            aborted: Arc::clone(&aborted),
        });
        Controller { sequence, aborted }
    }

    fn translation_is_stale(&self, sequence: u64, aborted: &AtomicBool) -> bool {
        sequence != self.translate_sequence.load(Ordering::SeqCst) || aborted.load(Ordering::SeqCst)
    }

    fn forget_current_controller(&self, sequence: u64) {
        let mut controllers = self.lock_controllers();
        if controllers
            .as_ref()
            .is_some_and(|controller| controller.sequence == sequence)
        {
            *controllers = None;
        }
    }

    fn lock_controllers(&self) -> MutexGuard<'_, Option<Controller>> {
        self.current_controller
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn lock_active_adapter(&self) -> MutexGuard<'_, Option<Arc<dyn TranslationProvider>>> {
        self.active_adapter
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

fn provider_input(input: &TranslationInput) -> ProviderTranslationInput {
    ProviderTranslationInput {
        text: js_template_string(input.text.as_ref()),
        source: wire_source_selection(input.source.as_ref()),
        target_language: js_template_string(input.target_language.as_ref()),
        format: wire_format(input.format.as_ref()),
    }
}

fn wire_source_selection(source: Option<&Value>) -> SourceLanguageSelection {
    source
        .filter(|value| value.get("mode").and_then(Value::as_str) == Some("explicit"))
        .map_or(SourceLanguageSelection::Auto, |value| {
            SourceLanguageSelection::Explicit {
                code: js_template_string(value.get("code")),
            }
        })
}

fn wire_format(format: Option<&Value>) -> Option<String> {
    match format {
        None | Some(Value::Null) => None,
        Some(value) => Some(js_template_string(Some(value))),
    }
}
