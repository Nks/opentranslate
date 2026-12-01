use opentranslate_core::types::secrets::SecretsSetRequest;
use opentranslate_ffi::records::FfiSecretsSetRequest;
use serde_json::Value;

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
        provider_id: Some(Value::String("libretranslate".to_owned())),
        secret: Some(Value::String(SECRET.to_owned())),
    };
    let text = format!("{request:?}");
    assert!(!text.contains(SECRET), "secret leaked into: {text}");
    assert!(text.contains("<redacted>"));
    assert!(text.contains("libretranslate"));
}
