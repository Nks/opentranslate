use std::path::Path;
use std::sync::Arc;

use crate::Clock;
use crate::error::CoreError;
use crate::secrets::backend::{InMemoryBackend, SecretBackend};
use crate::secrets::keyring_store::KeyringBackend;
use crate::secrets::store::{SecretRead, SecretReadObserver, SecretStore};
use crate::secrets::vault::Vault;

/// The vault as code outside the crate can hold it: opaque, built only by the
/// constructors below, and typed so no call on it can return a stored
/// secret (ADR-010). Reads exist only through the crate-private `SecretRead`
/// the core's provider adapters will use.
pub struct SecretsVault(Vault);

impl SecretsVault {
    /// A vault holding secrets in the OS keystore and `lastUpdated` metadata
    /// in `secrets.json` inside the injected data directory.
    #[must_use]
    pub fn keyring(
        data_dir: &Path,
        clock: Arc<dyn Clock>,
        on_read: Option<SecretReadObserver>,
    ) -> Self {
        Self::build(Arc::new(KeyringBackend), data_dir, clock, on_read)
    }

    /// A vault holding secrets in memory while writing the same on-disk
    /// metadata as the keyring vault; the parity harness default.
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

    /// A vault with no keystore: secrets live in memory only, nothing on disk,
    /// every store reports `ephemeral` like today's unavailable encryption.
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
