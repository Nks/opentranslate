pub mod error;
pub mod types;

pub use error::{CoreError, ErrorParts};
pub use types::{
    documents, history, js_json, js_number, languages, providers, quick_translate, secrets,
    settings, translation,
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
