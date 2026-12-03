mod settings_common;

use serde_json::json;
use settings_common::{Fixture, unknown_parts};

#[test]
fn nullable_app_fields_accept_null_and_clear_the_value() {
    let fixture = Fixture::new();
    fixture
        .update(json!({"app": {"defaultTargetLanguage": "es"}}))
        .expect("set");
    let cleared = fixture
        .update(json!({"app": {"defaultTargetLanguage": null}}))
        .expect("clear");
    assert!(cleared.app.default_target_language.is_none());
    let parts = unknown_parts(
        fixture
            .update(json!({"app": {"defaultTargetLanguage": 5}}))
            .expect_err("reject"),
    );
    assert_eq!(
        parts.detail.as_deref(),
        Some("must be a non-empty string or null")
    );
}

#[test]
fn non_object_app_patch_is_rejected_at_the_boundary_before_merging() {
    let fixture = Fixture::new();
    for bad in [json!("xy"), json!(null), json!(42), json!([1])] {
        let parts = unknown_parts(
            fixture
                .update(json!({"app": bad}))
                .expect_err("non-object app patch"),
        );
        assert_eq!(parts.app_text, "Invalid settings update at app: ");
        assert_eq!(parts.detail.as_deref(), Some("must be an object"));
    }
    assert!(!fixture.exists());
    assert_eq!(fixture.get().app.debounce_ms, 350);
}

#[test]
fn non_object_providers_patch_is_rejected_and_leaves_the_file_untouched() {
    let fixture = Fixture::new();
    fixture
        .update(json!({"app": {"debounceMs": 400}}))
        .expect("write first");
    let before = fixture.read_text();
    let parts = unknown_parts(
        fixture
            .update(json!({"providers": null}))
            .expect_err("null is present"),
    );
    assert_eq!(parts.app_text, "Invalid settings update at providers: ");
    assert_eq!(fixture.read_text(), before);
}

#[test]
fn a_bad_field_inside_an_app_patch_rejects_before_anything_is_written() {
    let fixture = Fixture::new();
    let parts = unknown_parts(
        fixture
            .update(json!({
                "app": {"theme": "dark", "debounceMs": "fast", "historyEnabled": false},
                "providers": {"google": {"enabled": true}}
            }))
            .expect_err("reject"),
    );
    assert_eq!(
        parts.app_text,
        "Invalid settings update at app.debounceMs: "
    );
    assert!(!fixture.exists());
    let after = settings_common::snapshot_json(
        &fixture
            .update(json!({"app": {"debounceMs": 600}}))
            .expect("writer not stalled"),
    );
    assert_eq!(after["app"]["debounceMs"], json!(600));
    assert_eq!(after["app"]["theme"], json!("system"));
}
