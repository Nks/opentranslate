use std::collections::HashMap;
use std::sync::Mutex;

use crate::error::CoreError;
use crate::secrets::poisoned;

/// The keystore half of the vault; secrets live here, metadata in the file.
pub(crate) trait SecretBackend: Send + Sync {
    /// Whether this keystore can hold secrets for the life of the process.
    fn store_available(&self) -> bool;

    /// Stores the secret, replacing any previous one for the provider.
    ///
    /// # Errors
    /// Unknown-category errors carrying the keystore's own failure text.
    fn store(&self, provider_id: &str, secret: &str) -> Result<(), CoreError>;

    /// Reads the stored secret; `Ok(None)` means the provider has none.
    ///
    /// # Errors
    /// Unknown-category errors carrying the keystore's own failure text.
    fn fetch(&self, provider_id: &str) -> Result<Option<String>, CoreError>;

    /// Whether the keystore holds a secret for the provider, without
    /// retrieving any secret data.
    ///
    /// # Errors
    /// Unknown-category errors carrying the keystore's own failure text.
    fn contains(&self, provider_id: &str) -> Result<bool, CoreError>;

    /// Forgets the provider's secret; an unknown provider is a no-op.
    ///
    /// # Errors
    /// Unknown-category errors carrying the keystore's own failure text.
    fn remove(&self, provider_id: &str) -> Result<(), CoreError>;
}

/// The keystore for tests and the parity harness; secrets live in process memory.
pub(crate) struct InMemoryBackend {
    available: bool,
    secrets: Mutex<HashMap<String, String>>,
}

impl InMemoryBackend {
    /// A keystore that accepts secrets but never touches disk.
    pub(crate) fn accepting() -> Self {
        Self::with_availability(true)
    }

    /// A keystore standing in for "no OS keychain": every store reports ephemeral.
    pub(crate) fn unavailable() -> Self {
        Self::with_availability(false)
    }

    fn with_availability(available: bool) -> Self {
        Self {
            available,
            secrets: Mutex::new(HashMap::new()),
        }
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, HashMap<String, String>>, CoreError> {
        self.secrets
            .lock()
            .map_err(|_| poisoned("in-memory secret map"))
    }
}

impl SecretBackend for InMemoryBackend {
    fn store_available(&self) -> bool {
        self.available
    }

    fn store(&self, provider_id: &str, secret: &str) -> Result<(), CoreError> {
        self.lock()?
            .insert(provider_id.to_owned(), secret.to_owned());
        Ok(())
    }

    fn fetch(&self, provider_id: &str) -> Result<Option<String>, CoreError> {
        Ok(self.lock()?.get(provider_id).cloned())
    }

    fn contains(&self, provider_id: &str) -> Result<bool, CoreError> {
        Ok(self.lock()?.contains_key(provider_id))
    }

    fn remove(&self, provider_id: &str) -> Result<(), CoreError> {
        self.lock()?.remove(provider_id);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{InMemoryBackend, SecretBackend};
    use std::sync::Arc;

    #[test]
    fn accepting_keystore_round_trips_and_removes() {
        let backend = InMemoryBackend::accepting();
        assert!(backend.store_available());
        assert!(!backend.contains("google").unwrap());
        backend.store("google", "s3cr3t").unwrap();
        assert!(backend.contains("google").unwrap());
        assert_eq!(backend.fetch("google").unwrap().as_deref(), Some("s3cr3t"));
        backend.store("google", "replaced").unwrap();
        assert_eq!(
            backend.fetch("google").unwrap().as_deref(),
            Some("replaced")
        );
        backend.remove("google").unwrap();
        assert_eq!(backend.fetch("google").unwrap(), None);
        assert!(!backend.contains("google").unwrap());
    }

    #[test]
    fn unavailable_keystore_reports_itself_and_keeps_nothing() {
        let backend = InMemoryBackend::unavailable();
        assert!(!backend.store_available());
        assert_eq!(backend.fetch("google").unwrap(), None);
        assert!(!backend.contains("google").unwrap());
    }

    #[test]
    fn different_providers_never_collide() {
        let backend = InMemoryBackend::accepting();
        backend.store("google", "g").unwrap();
        backend.store("libretranslate", "l").unwrap();
        assert_eq!(backend.fetch("google").unwrap().as_deref(), Some("g"));
        assert_eq!(
            backend.fetch("libretranslate").unwrap().as_deref(),
            Some("l")
        );
    }

    #[test]
    fn in_memory_backend_is_send_and_sync() {
        fn assert_sync<T: Send + Sync>() {}
        assert_sync::<InMemoryBackend>();
        assert_sync::<Arc<InMemoryBackend>>();
    }
}
