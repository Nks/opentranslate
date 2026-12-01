pub mod error;
pub mod history;
#[doc(hidden)]
pub mod ported;
pub mod settings;
pub mod types;

pub use error::{CoreError, ErrorParts};
pub use history::{Clock, HistoryService, IdSource, SettingsStore};
pub use types::{
    documents, js_json, js_number, languages, providers, quick_translate, secrets, translation,
};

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
