#![allow(clippy::module_name_repetitions)]

mod backend;
mod handle;
mod keyring_store;
mod metadata;
mod service;
mod store;
mod vault;

use crate::error::{CoreError, ErrorParts};

pub use handle::SecretsVault;
pub use service::SecretsService;
pub(crate) use store::SecretRead;
pub use store::{SecretReadObserver, SecretStore};

pub(crate) fn poisoned(what: &str) -> CoreError {
    CoreError::InternalAppError(ErrorParts::app(
        "Error",
        &format!("Secrets vault {what} lock is poisoned."),
    ))
}

#[cfg(test)]
mod metadata_cases;
#[cfg(test)]
mod metadata_write_cases;
#[cfg(test)]
mod service_cases;
#[cfg(test)]
mod vault_cases;
#[cfg(test)]
mod vault_lock_cases;

#[cfg(test)]
pub(crate) mod tests {
    use crate::Clock;
    use std::sync::atomic::{AtomicI64, Ordering};

    pub(crate) struct FixedClock(AtomicI64);

    impl FixedClock {
        pub(crate) const fn new(ms: i64) -> Self {
            Self(AtomicI64::new(ms))
        }
    }

    impl Clock for FixedClock {
        fn now_ms(&self) -> i64 {
            self.0.load(Ordering::SeqCst)
        }

        fn now_iso(&self) -> String {
            crate::history::iso_utc(self.now_ms())
        }
    }
}
