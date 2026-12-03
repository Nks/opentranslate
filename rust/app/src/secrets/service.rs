use std::sync::Arc;

use crate::error::{CoreError, ErrorParts};
use crate::providers::known_provider_ids;
use crate::secrets::store::SecretStore;
use crate::types::secrets::{
    SecretsSetRequest, SecretsSetResponse, SecretsTestRequest, SecretsTestResponse,
};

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
        ensure_known_provider(&request.provider_id)?;
        let ephemeral = !self.vault.is_available();
        if request.secret.trim().is_empty() {
            self.vault.delete(&request.provider_id)?;
            return Ok(SecretsSetResponse {
                stored: false,
                ephemeral,
            });
        }
        self.vault.set(&request.provider_id, &request.secret)?;
        Ok(SecretsSetResponse {
            stored: true,
            ephemeral,
        })
    }

    pub fn secrets_test(
        &self,
        request: &SecretsTestRequest,
    ) -> Result<SecretsTestResponse, CoreError> {
        ensure_known_provider(&request.provider_id)?;
        let (present, last_updated) = self.vault.test(&request.provider_id)?;
        Ok(SecretsTestResponse {
            present,
            last_updated,
        })
    }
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
