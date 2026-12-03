use opentranslate_core::types::secrets::{SecretsSetRequest, SecretsTestRequest};
use opentranslate_ffi::records::{FfiSecretsSetRequest, FfiSecretsTestRequest};

const SECRET: &str = "sup3r-secret-material-must-never-be-printed";

#[test]
fn the_ffi_record_debug_redacts_the_secret() {
    let request = FfiSecretsSetRequest {
        provider_id: "libretranslate".to_owned(),
        secret: SECRET.to_owned(),
    };
    let text = format!("{request:?}");
    assert!(!text.contains(SECRET), "secret leaked into: {text}");
    assert!(text.contains("<redacted>"));
    assert!(text.contains("libretranslate"));
}

#[test]
fn the_core_request_debug_redacts_the_secret() {
    let request = SecretsSetRequest {
        provider_id: "libretranslate".to_owned(),
        secret: SECRET.to_owned(),
    };
    let text = format!("{request:?}");
    assert!(!text.contains(SECRET), "secret leaked into: {text}");
    assert!(text.contains("<redacted>"));
    assert!(text.contains("libretranslate"));
}

#[test]
fn the_secrets_types_without_secrets_debug_their_own_fields() {
    let probe = "present-in-debug-when-typed";
    let request = SecretsTestRequest {
        provider_id: probe.to_owned(),
    };
    assert!(format!("{request:?}").contains(probe));
    let ffi_request = FfiSecretsTestRequest {
        provider_id: probe.to_owned(),
    };
    assert!(format!("{ffi_request:?}").contains(probe));
}
