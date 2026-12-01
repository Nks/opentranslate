mod settings_common;

use opentranslate_core::settings::SettingsPlatform;
use serde_json::json;
use settings_common::{DEFAULT_BYTES, Fixture, default_file, unknown_parts};

#[test]
fn fresh_dir_get_returns_defaults_and_creates_no_file() {
    let fixture = Fixture::new();
    let snapshot = settings_common::snapshot_json(&fixture.get());
    let expected = default_file();
    assert_eq!(snapshot["app"], expected["app"]);
    assert_eq!(snapshot["providers"], expected["providers"]);
    assert!(!fixture.exists());
}

#[test]
fn update_lands_byte_exact_and_get_sees_it() {
    let fixture = Fixture::new();
    let snapshot = settings_common::snapshot_json(
        &fixture
            .update(json!({"app": {"debounceMs": 600}}))
            .expect("update"),
    );
    assert_eq!(snapshot["app"]["debounceMs"], json!(600));
    let expected = DEFAULT_BYTES.replace("\"debounceMs\": 350", "\"debounceMs\": 600");
    assert_eq!(fixture.read_text(), expected);
    assert_eq!(fixture.get().app.debounce_ms.value(), 600.0);
    assert!(!fixture.entries().iter().any(|name| {
        std::path::Path::new(name)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("tmp"))
    }));
}

#[test]
fn update_rejects_invalid_debounce_with_no_file() {
    let fixture = Fixture::new();
    let parts = unknown_parts(
        fixture
            .update(json!({"app": {"debounceMs": 5001}}))
            .expect_err("reject"),
    );
    assert_eq!(
        parts.app_text,
        "Invalid settings update at app.debounceMs: "
    );
    assert_eq!(
        parts.detail.as_deref(),
        Some("Too big: expected number to be <=5000")
    );
    assert_eq!(
        parts.message,
        format!(
            "{}{}",
            parts.app_text,
            parts.detail.as_deref().expect("detail")
        )
    );
    assert_eq!(parts.name, "Error");
    assert!(!fixture.exists());
    assert_eq!(fixture.get().app.debounce_ms.value(), 350.0);
}

#[test]
fn update_rejects_partial_nested_shortcuts() {
    let fixture = Fixture::new();
    let parts = unknown_parts(
        fixture
            .update(json!({"app": {"shortcuts": {"quickTranslate": "CommandOrControl+Shift+X"}}}))
            .expect_err("reject"),
    );
    assert_eq!(
        parts.app_text,
        "Invalid settings update at app.shortcuts.openMain: "
    );
    assert!(!fixture.exists());
}

#[test]
fn unknown_app_key_survives_write_until_next_load() {
    let fixture = Fixture::new();
    let snapshot = settings_common::snapshot_json(
        &fixture
            .update(json!({"app": {"zzExtra": 1}}))
            .expect("update"),
    );
    assert_eq!(snapshot["app"]["zzExtra"], json!(1));
    assert!(fixture.read_text().contains("\"zzExtra\": 1"));
    let reloaded = settings_common::snapshot_json(&fixture.get());
    assert!(reloaded["app"].get("zzExtra").is_none());
    assert!(fixture.read_text().contains("\"zzExtra\": 1"));
    fixture
        .update(json!({"app": {"theme": "dark"}}))
        .expect("second");
    assert!(!fixture.read_text().contains("zzExtra"));
}

#[test]
fn provider_https_patch_merges_over_defaults() {
    let fixture = Fixture::new();
    let snapshot = settings_common::snapshot_json(
        &fixture
            .update(json!({"providers": {"libretranslate": {"endpoint": "https://x.example"}}}))
            .expect("update"),
    );
    let slice = &snapshot["providers"]["libretranslate"];
    assert_eq!(slice["endpoint"], json!("https://x.example"));
    assert_eq!(slice["enabled"], json!(false));
    assert_eq!(slice["requestTimeoutMs"], json!(15000));
    assert_eq!(slice["allowSelfSignedTls"], json!(false));
}

#[test]
fn provider_bad_url_rejects_and_leaves_file_untouched() {
    let fixture = Fixture::new();
    fixture
        .update(json!({"app": {"debounceMs": 400}}))
        .expect("first");
    let before = fixture.read_text();
    let parts = unknown_parts(
        fixture
            .update(json!({"providers": {"libretranslate": {"endpoint": "ftp://nope.example"}}}))
            .expect_err("reject"),
    );
    assert_eq!(
        parts.app_text,
        "Invalid settings patch for provider \"libretranslate\": "
    );
    assert_eq!(
        parts.detail.as_deref(),
        Some("endpoint must use http or https")
    );
    assert_eq!(fixture.read_text(), before);
}

#[test]
fn unknown_provider_patch_is_dropped() {
    let fixture = Fixture::new();
    let snapshot = settings_common::snapshot_json(
        &fixture
            .update(json!({"providers": {"bogus": {"a": 1}}}))
            .expect("update"),
    );
    let providers = snapshot["providers"].as_object().expect("map");
    let keys: Vec<&str> = providers.keys().map(String::as_str).collect();
    assert_eq!(keys, ["google", "libretranslate"]);
}

#[test]
fn target_history_keeps_raw_on_write_and_dedupes_on_read() {
    let fixture = Fixture::new();
    let snapshot = settings_common::snapshot_json(
        &fixture
            .update(json!({"app": {"targetHistory": ["a", "a", "b"]}}))
            .expect("update"),
    );
    assert_eq!(snapshot["app"]["targetHistory"], json!(["a", "a", "b"]));
    assert!(fixture.read_text().contains("\"a\",\n      \"a\""));
    assert_eq!(
        fixture.get().app.target_history,
        vec!["a".to_owned(), "b".to_owned()]
    );
}

#[test]
fn target_history_caps_at_five_on_read() {
    let fixture = Fixture::new();
    fixture
        .update(json!({"app": {"targetHistory": ["a", "b", "c", "d", "e", "f", "g"]}}))
        .expect("update");
    assert_eq!(
        fixture.get().app.target_history,
        ["a", "b", "c", "d", "e"].map(str::to_owned).to_vec()
    );
}

#[test]
fn target_history_rejects_empty_string() {
    let fixture = Fixture::new();
    let parts = unknown_parts(
        fixture
            .update(json!({"app": {"targetHistory": [""]}}))
            .expect_err("reject"),
    );
    assert_eq!(
        parts.app_text,
        "Invalid settings update at app.targetHistory.0: "
    );
}

#[test]
fn reset_writes_default_bytes() {
    let fixture = Fixture::new();
    fixture
        .update(json!({"app": {"debounceMs": 999}}))
        .expect("update");
    let snapshot = fixture.store.settings_reset().expect("reset");
    assert_eq!(snapshot.app.debounce_ms.value(), 350.0);
    assert_eq!(fixture.read_text(), DEFAULT_BYTES);
}

#[test]
fn rejected_update_does_not_stall_the_writer() {
    let fixture = Fixture::new();
    fixture
        .update(json!({"app": {"debounceMs": -42}}))
        .expect_err("reject");
    fixture
        .update(json!({"app": {"closeBehavior": "hide"}}))
        .expect("second");
    assert!(fixture.read_text().contains("\"closeBehavior\": \"hide\""));
}

#[test]
fn string_app_patch_is_rejected_at_the_boundary_before_merging() {
    let fixture = Fixture::new();
    let parts = unknown_parts(
        fixture
            .update(json!({"app": "xy"}))
            .expect_err("non-object app patch"),
    );
    assert_eq!(parts.app_text, "Invalid settings update at app: ");
    assert_eq!(
        parts.detail.as_deref(),
        Some("Invalid input: expected object, received string")
    );
    assert_eq!(
        parts.message,
        "Invalid settings update at app: Invalid input: expected object, received string"
    );
    assert!(!fixture.exists());
    assert_eq!(fixture.get().app.debounce_ms.value(), 350.0);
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
fn null_app_patch_is_rejected_at_the_boundary_before_merging() {
    let fixture = Fixture::new();
    let parts = unknown_parts(
        fixture
            .update(json!({"app": null}))
            .expect_err("null is present"),
    );
    assert_eq!(parts.app_text, "Invalid settings update at app: ");
    assert!(!fixture.exists());
}

#[test]
fn darwin_store_validates_accelerator_patch() {
    let fixture = Fixture::with_platform(SettingsPlatform::Darwin);
    let snapshot = settings_common::snapshot_json(
        &fixture
            .update(json!({
                "app": {
                    "shortcuts": {
                        "quickTranslate": "CommandOrControl+C+C",
                        "openMain": "CommandOrControl+Shift+T",
                        "quickTranslateEnabled": true
                    }
                }
            }))
            .expect("darwin validates for darwin"),
    );
    assert_eq!(
        snapshot["app"]["shortcuts"]["quickTranslate"],
        json!("CommandOrControl+C+C")
    );
}

#[test]
fn write_block_is_none_while_the_store_is_writable() {
    let fixture = Fixture::new();
    assert!(fixture.block().is_none());
    fixture.get();
    assert!(fixture.block().is_none());
    fixture
        .update(json!({"app": {"theme": "dark"}}))
        .expect("update");
    assert!(fixture.block().is_none());
    fixture.reset().expect("reset");
    assert!(fixture.block().is_none());
}
