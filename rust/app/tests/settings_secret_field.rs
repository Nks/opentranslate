mod settings_common;

use opentranslate_core::types::settings::GoogleAuthMode;
use serde_json::json;
use settings_common::{Fixture, internal_message, snapshot_json};

#[test]
fn a_provider_patch_carrying_the_api_key_field_is_rejected() {
    let fixture = Fixture::new();
    for provider in ["google", "libretranslate"] {
        let message = internal_message(
            fixture
                .update(json!({"providers": {provider: {"apiKey": "typed-value"}}}))
                .expect_err("reject"),
        );
        assert_eq!(
            message,
            format!(
                "Invalid settings patch for provider \"{provider}\": apiKey must be saved through the key field, not settings"
            )
        );
    }
    assert!(
        !fixture.exists(),
        "a rejected patch must not write the file"
    );
}

#[test]
fn a_provider_patch_clearing_the_api_key_field_is_rejected_too() {
    let fixture = Fixture::new();
    let message = internal_message(
        fixture
            .update(json!({"providers": {"google": {"apiKey": null}}}))
            .expect_err("reject"),
    );
    assert_eq!(
        message,
        "Invalid settings patch for provider \"google\": apiKey must be saved through the key field, not settings"
    );
}

#[test]
fn an_old_file_with_an_inline_key_loads_without_it_and_the_next_write_drops_it() {
    let fixture = Fixture::new();
    let old_file = json!({
        "schemaVersion": 1,
        "app": { "debounceMs": 350 },
        "providers": {
            "google": {
                "enabled": true,
                "authMode": "api-key",
                "apiKey": "old-inline-value"
            },
            "libretranslate": {
                "enabled": true,
                "endpoint": "http://localhost:5000",
                "apiKey": "old-inline-value"
            }
        }
    });
    fixture.seed(&old_file);
    let snapshot = fixture.get();
    assert!(snapshot.providers.google.enabled);
    assert_eq!(snapshot.providers.google.auth_mode, GoogleAuthMode::ApiKey);
    assert!(snapshot.providers.libretranslate.enabled);
    let snapshot_text = snapshot_json(&snapshot).to_string();
    assert!(
        !snapshot_text.contains("apiKey") && !snapshot_text.contains("old-inline-value"),
        "the snapshot must not carry the legacy key: {snapshot_text}"
    );
    fixture
        .update(json!({"app": {"debounceMs": 700}}))
        .expect("update");
    let written = fixture.read_text();
    assert!(
        !written.contains("apiKey") && !written.contains("old-inline-value"),
        "the plain-text key must leave the disk: {written}"
    );
    assert!(written.contains("\"debounceMs\": 700"), "{written}");
}
