uniffi::setup_scaffolding!();

#[uniffi::export]
fn version() -> String {
    opentranslate_core::version().to_string()
}

#[cfg(test)]
mod tests {
    use super::version;

    #[test]
    fn ffi_version_matches_core_version() {
        assert_eq!(version(), opentranslate_core::version());
    }
}
