pub mod core;
pub mod deps;
#[path = "documents/mod.rs"]
mod document_layer;
pub mod error;
pub mod history;
mod http;
#[doc(hidden)]
pub mod ported;
mod providers;
pub mod secrets;
pub mod settings;
pub mod types;

pub use core::{Core, CoreDeps};
pub use deps::{CoreEvents, NoopCoreEvents};
pub use error::{
    CoreError, ErrorCategory, ErrorParts, FormattedError, Thrown, format_error_category,
    format_error_message, is_known_category, map_http_status_to_category, to_error_category,
};
pub use history::{Clock, HistoryService, IdSource, SettingsStore};
pub use secrets::{SecretReadObserver, SecretStore, SecretsService, SecretsVault};
pub use types::{documents, js_json, js_number, languages, quick_translate, translation};

#[cfg(feature = "ffi")]
uniffi::setup_scaffolding!();

#[must_use]
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    use super::version;

    #[test]
    fn version_returns_crate_version() {
        assert_eq!(version(), "0.1.1");
    }
}
