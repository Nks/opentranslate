use crate::error::{CoreError, ErrorParts};
use crate::secrets::backend::SecretBackend;

const KEYRING_SERVICE: &str = "opentranslate-desktop";
const ENTRY_FAILURE: &str = "The OS keyring entry could not be created";
const STORE_FAILURE: &str = "The secret could not be stored in the OS keyring";
const FETCH_FAILURE: &str = "The secret could not be read from the OS keyring";
const CONTAINS_FAILURE: &str = "The OS keyring could not be checked";
const REMOVE_FAILURE: &str = "The secret could not be deleted from the OS keyring";

pub(crate) struct KeyringBackend;

impl KeyringBackend {
    fn entry(provider_id: &str) -> Result<keyring::v1::Entry, CoreError> {
        keyring::v1::Entry::new(KEYRING_SERVICE, provider_id)
            .map_err(|error| keyring_failure(ENTRY_FAILURE, &error))
    }
}

impl SecretBackend for KeyringBackend {
    fn store_available(&self) -> bool {
        keyring::v1::Entry::store_status().is_ok()
    }

    fn store(&self, provider_id: &str, secret: &str) -> Result<(), CoreError> {
        Self::entry(provider_id)?
            .set_password(secret)
            .map_err(|error| keyring_failure(STORE_FAILURE, &error))
    }

    fn fetch(&self, provider_id: &str) -> Result<Option<String>, CoreError> {
        match Self::entry(provider_id)?.get_password() {
            Ok(secret) => Ok(Some(secret)),
            Err(keyring::v1::Error::NoEntry) => Ok(None),
            Err(error) => Err(keyring_failure(FETCH_FAILURE, &error)),
        }
    }

    #[cfg(not(target_os = "macos"))]
    fn contains(&self, provider_id: &str) -> Result<bool, CoreError> {
        match Self::entry(provider_id)?.inner.get_attributes() {
            Ok(_) => Ok(true),
            Err(keyring::v1::Error::NoEntry) => Ok(false),
            Err(error) => Err(keyring_failure(CONTAINS_FAILURE, &error)),
        }
    }

    #[cfg(target_os = "macos")]
    fn contains(&self, provider_id: &str) -> Result<bool, CoreError> {
        self.fetch(provider_id).map(|secret| secret.is_some())
    }

    fn remove(&self, provider_id: &str) -> Result<(), CoreError> {
        match Self::entry(provider_id)?.delete_credential() {
            Ok(()) | Err(keyring::v1::Error::NoEntry) => Ok(()),
            Err(error) => Err(keyring_failure(REMOVE_FAILURE, &error)),
        }
    }
}

fn keyring_failure(base: &str, error: &keyring::v1::Error) -> CoreError {
    let text = match error {
        keyring::v1::Error::PlatformFailure(..)
        | keyring::v1::Error::NoStorageAccess(..)
        | keyring::v1::Error::NoEntry
        | keyring::v1::Error::BadEncoding(..)
        | keyring::v1::Error::BadStoreFormat(..)
        | keyring::v1::Error::TooLong(..)
        | keyring::v1::Error::Invalid(..)
        | keyring::v1::Error::NoDefaultStore
        | keyring::v1::Error::NotSupportedByStore(..) => format!("{base}: {error}"),
        _ => base.to_owned(),
    };
    CoreError::Unknown(ErrorParts::app("Error", &text))
}

#[cfg(test)]
mod tests {
    use super::{
        CONTAINS_FAILURE, ENTRY_FAILURE, FETCH_FAILURE, KeyringBackend, REMOVE_FAILURE,
        STORE_FAILURE, keyring_failure,
    };
    use crate::secrets::backend::SecretBackend;
    use keyring::v1::Error;
    use std::sync::Arc;

    fn platform_error(cause: &str) -> Box<dyn std::error::Error + Send + Sync> {
        Box::new(std::io::Error::other(cause))
    }

    fn assert_plain_app_text(error: &crate::error::CoreError, text: &str, case: &str) {
        assert_eq!(error.error_name(), "Error", "case: {case}");
        assert_eq!(error.category_id(), "unknown", "case: {case}");
        assert_eq!(error.parts().app_text, text, "case: {case}");
        assert_eq!(error.parts().message, text, "case: {case}");
        assert_eq!(error.parts().detail, None, "case: {case}");
    }

    #[test]
    fn keyring_backend_is_send_and_sync() {
        fn assert_sync<T: Send + Sync>() {}
        assert_sync::<KeyringBackend>();
        assert_sync::<Arc<dyn SecretBackend>>();
    }

    #[test]
    fn every_operation_names_itself_across_the_five_bases() {
        let blob_error = Error::BadDataFormat(b"secret-bytes".to_vec(), platform_error("locked"));
        for base in [
            ENTRY_FAILURE,
            STORE_FAILURE,
            FETCH_FAILURE,
            CONTAINS_FAILURE,
            REMOVE_FAILURE,
        ] {
            let error = keyring_failure(base, &blob_error);
            assert_plain_app_text(&error, base, base);
        }
    }

    #[test]
    fn display_safe_keyring_errors_carry_their_cause() {
        for error in [
            Error::NoEntry,
            Error::BadEncoding(b"opaque-bytes".to_vec()),
            Error::BadStoreFormat("index broken".to_owned()),
            Error::TooLong("password".to_owned(), 1024),
            Error::Invalid("username".to_owned(), "is empty".to_owned()),
            Error::NoDefaultStore,
            Error::NotSupportedByStore("no secrets service".to_owned()),
            Error::PlatformFailure(platform_error("permission denied")),
            Error::NoStorageAccess(platform_error("collection is locked")),
        ] {
            let mapped = keyring_failure(STORE_FAILURE, &error);
            assert!(
                mapped
                    .parts()
                    .app_text
                    .starts_with(&format!("{STORE_FAILURE}: ")),
                "case: {error:?}"
            );
        }
        let locked = keyring_failure(
            STORE_FAILURE,
            &Error::NoStorageAccess(platform_error("collection is locked")),
        );
        assert!(
            locked.parts().app_text.contains("collection is locked"),
            "text: {}",
            locked.parts().app_text
        );
    }

    #[test]
    fn blob_carrying_keyring_errors_report_their_base_text_only() {
        for error in [
            Error::BadDataFormat(b"secret-bytes".to_vec(), platform_error("bad blob")),
            Error::Ambiguous(vec![]),
        ] {
            let mapped = keyring_failure(FETCH_FAILURE, &error);
            assert_plain_app_text(&mapped, FETCH_FAILURE, &format!("{error:?}"));
        }
    }
}
