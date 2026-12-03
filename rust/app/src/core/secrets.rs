use crate::core::Core;
use crate::error::CoreError;
use crate::types::secrets::{
    SecretsSetRequest, SecretsSetResponse, SecretsTestRequest, SecretsTestResponse,
};

impl Core {
    pub fn secrets_set(
        &self,
        request: &SecretsSetRequest,
    ) -> Result<SecretsSetResponse, CoreError> {
        self.secrets.secrets_set(request)
    }

    pub fn secrets_test(
        &self,
        request: &SecretsTestRequest,
    ) -> Result<SecretsTestResponse, CoreError> {
        self.secrets.secrets_test(request)
    }
}
