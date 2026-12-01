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

/// The channel surface for `secrets:set` and `secrets:test`; the vault does
/// the storage, this layer converts request fields the way JavaScript does
/// and rejects provider ids outside the provider registry before any vault
/// access.
pub struct SecretsService {
    vault: Arc<dyn SecretStore>,
}

impl SecretsService {
    /// Wraps the injected vault (keychain-backed in production, in-memory for
    /// tests and the parity harness).
    #[must_use]
    pub fn new(vault: Arc<dyn SecretStore>) -> Self {
        Self { vault }
    }

    /// `secrets:set`: a secret that is empty after trimming whitespace
    /// removes the provider's stored key and answers `stored: false`; any
    /// other secret is stored exactly as given and answers `stored: true`;
    /// `ephemeral` reflects keystore availability captured at vault
    /// construction.
    ///
    /// # Errors
    /// `Unknown provider: <id>` for an id outside the provider registry, the
    /// core's `TypeError` for non-string secrets in persisted mode (the
    /// Electron binding text varies, so the core authored this one), and the
    /// vault's metadata, store or delete failures.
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

    /// `secrets:test`: presence and stored `lastUpdated`, never the secret.
    ///
    /// # Errors
    /// `Unknown provider: <id>` for an id outside the provider registry, and
    /// the vault's metadata read and keystore lookup failures.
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
