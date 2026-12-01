use crate::error::{CoreError, ErrorParts};
use crate::secrets::backend::SecretBackend;

const KEYRING_SERVICE: &str = "opentranslate-desktop";

/// The OS keystore: macOS Keychain and Linux Secret Service via the keyring
/// crate, one entry per provider id under the `opentranslate-desktop` service.
pub(crate) struct KeyringBackend;

impl KeyringBackend {
    fn entry(provider_id: &str) -> Result<keyring::v1::Entry, CoreError> {
        keyring::v1::Entry::new(KEYRING_SERVICE, provider_id)
            .map_err(|error| library_failure(&error))
    }
}

impl SecretBackend for KeyringBackend {
    fn store_available(&self) -> bool {
        keyring::v1::Entry::store_status().is_ok()
    }

    fn store(&self, provider_id: &str, secret: &str) -> Result<(), CoreError> {
        Self::entry(provider_id)?
            .set_password(secret)
            .map_err(|error| library_failure(&error))
    }

    fn fetch(&self, provider_id: &str) -> Result<Option<String>, CoreError> {
        match Self::entry(provider_id)?.get_password() {
            Ok(secret) => Ok(Some(secret)),
            Err(keyring::v1::Error::NoEntry) => Ok(None),
            Err(error) => Err(library_failure(&error)),
        }
    }

    #[cfg(not(target_os = "macos"))]
    fn contains(&self, provider_id: &str) -> Result<bool, CoreError> {
        match Self::entry(provider_id)?.inner.get_attributes() {
            Ok(_) => Ok(true),
            Err(keyring::v1::Error::NoEntry) => Ok(false),
            Err(error) => Err(library_failure(&error)),
        }
    }

    /// The `keyring` v1 surface exposes no lookup that answers Keychain
    /// presence without retrieving the password: `get_attributes` falls back
    /// to the credential's `get_secret` on the macOS store, so presence here
    /// still reads the entry.
    #[cfg(target_os = "macos")]
    fn contains(&self, provider_id: &str) -> Result<bool, CoreError> {
        self.fetch(provider_id).map(|secret| secret.is_some())
    }

    fn remove(&self, provider_id: &str) -> Result<(), CoreError> {
        match Self::entry(provider_id)?.delete_credential() {
            Ok(()) | Err(keyring::v1::Error::NoEntry) => Ok(()),
            Err(error) => Err(library_failure(&error)),
        }
    }
}

fn library_failure(error: &keyring::v1::Error) -> CoreError {
    let message = error.to_string();
    CoreError::Unknown(ErrorParts::with_detail("Error", &message, "", &message))
}

#[cfg(test)]
mod tests {
    use super::KeyringBackend;
    use crate::secrets::backend::SecretBackend;
    use std::sync::Arc;

    #[test]
    fn keyring_backend_is_send_and_sync() {
        fn assert_sync<T: Send + Sync>() {}
        assert_sync::<KeyringBackend>();
        assert_sync::<Arc<dyn SecretBackend>>();
    }
}
