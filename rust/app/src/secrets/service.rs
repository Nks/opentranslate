use std::sync::Arc;

use serde_json::Value;

use crate::error::{CoreError, ErrorParts};
use crate::providers::known_provider_ids;
use crate::secrets::store::SecretStore;
use crate::types::js_template_string;
use crate::types::secrets::{
    SecretsSetRequest, SecretsSetResponse, SecretsTestRequest, SecretsTestResponse,
};

const CORE_ENCRYPT_MESSAGE: &str = "safeStorage.encryptString requires a string";

pub struct SecretsService {
    vault: Arc<dyn SecretStore>,
}

impl SecretsService {
    #[must_use]
    pub fn new(vault: Arc<dyn SecretStore>) -> Self {
        Self { vault }
    }

    pub fn secrets_set(
        &self,
        request: &SecretsSetRequest,
    ) -> Result<SecretsSetResponse, CoreError> {
        let provider_id = key_text(request.provider_id.as_ref());
        ensure_known_provider(&provider_id)?;
        let ephemeral = !self.vault.is_available();
        let secret = secret_text(request.secret.as_ref(), ephemeral)?;
        if secret.trim().is_empty() {
            self.vault.delete(&provider_id)?;
            return Ok(SecretsSetResponse {
                stored: false,
                ephemeral,
            });
        }
        self.vault.set(&provider_id, &secret)?;
        Ok(SecretsSetResponse {
            stored: true,
            ephemeral,
        })
    }

    pub fn secrets_test(
        &self,
        request: &SecretsTestRequest,
    ) -> Result<SecretsTestResponse, CoreError> {
        let provider_id = key_text(request.provider_id.as_ref());
        ensure_known_provider(&provider_id)?;
        let (present, last_updated) = self.vault.test(&provider_id)?;
        Ok(SecretsTestResponse {
            present,
            last_updated,
        })
    }
}

fn key_text(provider_id: Option<&Value>) -> String {
    js_template_string(provider_id)
}

fn ensure_known_provider(provider_id: &str) -> Result<(), CoreError> {
    if known_provider_ids().contains(&provider_id) {
        return Ok(());
    }
    Err(CoreError::Unknown(ErrorParts::app(
        "Error",
        &format!("Unknown provider: {provider_id}"),
    )))
}

fn secret_text(secret: Option<&Value>, ephemeral: bool) -> Result<String, CoreError> {
    if let Some(Value::String(text)) = secret {
        return Ok(text.clone());
    }
    if ephemeral {
        return Ok(js_template_string(secret));
    }
    Err(core_encrypt_rejection())
}

fn core_encrypt_rejection() -> CoreError {
    CoreError::Unknown(ErrorParts::with_detail(
        "TypeError",
        CORE_ENCRYPT_MESSAGE,
        "",
        CORE_ENCRYPT_MESSAGE,
    ))
}
