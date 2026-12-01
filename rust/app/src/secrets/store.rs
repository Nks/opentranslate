use std::sync::Arc;

use crate::error::CoreError;

/// Core-owned vault seam for provider secrets, shaped like CONTRACT section 8
/// minus the plaintext read: every method here answers without ever carrying
/// a secret, so no code outside the core can pull one through it (ADR-010).
/// The methods are synchronous because the core adds no runtime; the async
/// wrappers belong to the FFI layer that will expose them.
pub trait SecretStore: Send + Sync {
    /// Whether the OS keystore was reachable when the vault was built; the
    /// vault stays ephemeral for its whole life when this is false.
    fn is_available(&self) -> bool;

    /// Stores the secret for the provider, replacing any previous one.
    ///
    /// # Errors
    /// Unknown-category errors when the keystore or the metadata write fails.
    fn set(&self, provider_id: &str, secret: &str) -> Result<(), CoreError>;

    /// Reports whether the vault holds a core-stored secret for the provider,
    /// with its `lastUpdated` metadata; a foreign ciphertext alone answers absent.
    ///
    /// # Errors
    /// Unknown-category errors when the metadata read or the keystore lookup fails.
    fn test(&self, provider_id: &str) -> Result<(bool, Option<String>), CoreError>;

    /// Removes the provider's secret and metadata; an unknown provider is a no-op.
    ///
    /// # Errors
    /// Unknown-category errors when the keystore or the metadata write fails.
    fn delete(&self, provider_id: &str) -> Result<(), CoreError>;
}

/// The plaintext door the CONTRACT section 8 `get_main_only` names; the core's
/// provider adapters call it and nothing outside the crate can name this
/// trait (ADR-010).
#[allow(dead_code)]
pub(crate) trait SecretRead: Send + Sync {
    /// Reads the provider's stored plaintext; `Ok(None)` means the vault
    /// holds none.
    ///
    /// # Errors
    /// Unknown-category errors when the metadata read or the keystore read fails.
    fn read_secret(&self, provider_id: &str) -> Result<Option<String>, CoreError>;
}

/// Receives the provider id of every plaintext read, never the value; the
/// parity harness turns these into its `vault_read` effect lines.
pub type SecretReadObserver = Arc<dyn Fn(&str) + Send + Sync>;
