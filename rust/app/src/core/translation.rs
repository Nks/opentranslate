use std::sync::Arc;
use std::sync::MutexGuard;
use std::sync::PoisonError;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;

use crate::core::Core;
use crate::error::CoreError;
use crate::error::ErrorCategory;
use crate::http::app_message_error;
use crate::providers::{ProviderTranslationInput, TranslationProvider};
use crate::types::translation::{LanguageDetectionResult, TranslationInput, TranslationOutput};

const NO_ACTIVE_PROVIDER: &str = "No provider is active.";

pub(crate) struct Controller {
    pub(crate) sequence: u64,
    pub(crate) aborted: Arc<AtomicBool>,
}

impl Core {
    pub async fn translate(
        &self,
        input: &TranslationInput,
    ) -> Result<Option<TranslationOutput>, CoreError> {
        let Some(adapter) = self.current_adapter() else {
            return Err(app_message_error(
                ErrorCategory::InternalAppError,
                NO_ACTIVE_PROVIDER,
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

    pub fn translate_cancel(&self) {
        self.abort_current_controller();
    }

    pub async fn detect(&self, text: String) -> Result<LanguageDetectionResult, CoreError> {
        let Some(adapter) = self.current_adapter() else {
            return Err(app_message_error(
                ErrorCategory::InternalAppError,
                NO_ACTIVE_PROVIDER,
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
        text: input.text.clone(),
        source: input.source.clone(),
        target_language: input.target_language.clone(),
        format: input.format.clone(),
    }
}
