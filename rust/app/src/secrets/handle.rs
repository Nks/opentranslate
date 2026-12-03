use std::path::Path;
use std::sync::Arc;

use crate::Clock;
use crate::error::CoreError;
use crate::secrets::backend::{InMemoryBackend, SecretBackend};
use crate::secrets::keyring_store::KeyringBackend;
use crate::secrets::store::{SecretRead, SecretReadObserver, SecretStore};
use crate::secrets::vault::Vault;

pub struct SecretsVault(Vault);

impl SecretsVault {
    #[must_use]
    pub fn keyring(
        data_dir: &Path,
        clock: Arc<dyn Clock>,
        on_read: Option<SecretReadObserver>,
    ) -> Self {
        Self::build(Arc::new(KeyringBackend), data_dir, clock, on_read)
    }

    #[must_use]
    pub fn in_memory(
        data_dir: &Path,
        clock: Arc<dyn Clock>,
        on_read: Option<SecretReadObserver>,
    ) -> Self {
        Self::build(
            Arc::new(InMemoryBackend::accepting()),
            data_dir,
            clock,
            on_read,
        )
    }

    #[must_use]
    pub fn ephemeral(
        data_dir: &Path,
        clock: Arc<dyn Clock>,
        on_read: Option<SecretReadObserver>,
    ) -> Self {
        Self::build(
            Arc::new(InMemoryBackend::unavailable()),
            data_dir,
            clock,
            on_read,
        )
    }

    fn build(
        backend: Arc<dyn SecretBackend>,
        data_dir: &Path,
        clock: Arc<dyn Clock>,
        on_read: Option<SecretReadObserver>,
    ) -> Self {
        Self(Vault::new(backend, data_dir, clock, on_read))
    }
}

impl SecretStore for SecretsVault {
    fn is_available(&self) -> bool {
        self.0.is_available()
    }

    fn set(&self, provider_id: &str, secret: &str) -> Result<(), CoreError> {
        self.0.set(provider_id, secret)
    }

    fn test(&self, provider_id: &str) -> Result<(bool, Option<String>), CoreError> {
        self.0.test(provider_id)
    }

    fn delete(&self, provider_id: &str) -> Result<(), CoreError> {
        self.0.delete(provider_id)
    }
}

impl SecretRead for SecretsVault {
    fn read_secret(&self, provider_id: &str) -> Result<Option<String>, CoreError> {
        self.0.read_secret(provider_id)
    }
}
