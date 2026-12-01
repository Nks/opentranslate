use crate::core::Core;
use crate::error::CoreError;
use crate::types::secrets::{
    SecretsSetRequest, SecretsSetResponse, SecretsTestRequest, SecretsTestResponse,
};

impl Core {
    /// `secrets:set`: stores the secret in the vault or removes the key when
    /// it is empty after trimming; the value never comes back out.
    ///
    /// # Errors
    /// The secrets service's registry, vault, and metadata errors, unchanged.
    pub fn secrets_set(
        &self,
        request: &SecretsSetRequest,
    ) -> Result<SecretsSetResponse, CoreError> {
        self.secrets.secrets_set(request)
    }

    /// `secrets:test`: presence and stored `lastUpdated`, never the secret.
    ///
    /// # Errors
    /// The secrets service's registry and vault errors, unchanged.
    pub fn secrets_test(
        &self,
        request: &SecretsTestRequest,
    ) -> Result<SecretsTestResponse, CoreError> {
        self.secrets.secrets_test(request)
    }
}
