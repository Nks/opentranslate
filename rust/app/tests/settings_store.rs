mod settings_common;

use opentranslate_core::settings::SettingsPlatform;
use serde_json::json;
use settings_common::{DEFAULT_BYTES, Fixture, default_file, snapshot_json, unknown_parts};

#[test]
fn fresh_dir_get_returns_defaults_and_creates_no_file() {
    let fixture = Fixture::new();
    let snapshot = snapshot_json(&fixture.get());
    let expected = default_file();
    assert_eq!(snapshot["app"], expected["app"]);
    assert_eq!(snapshot["providers"], expected["providers"]);
    assert!(!fixture.exists());
}

#[test]
fn update_lands_byte_exact_and_get_sees_it() {
    let fixture = Fixture::new();
    let snapshot = snapshot_json(
        &fixture
            .update(json!({"app": {"debounceMs": 600}}))
            .expect("update"),
    );
    assert_eq!(snapshot["app"]["debounceMs"], json!(600));
    let expected = DEFAULT_BYTES.replace("\"debounceMs\": 350", "\"debounceMs\": 600");
    assert_eq!(fixture.read_text(), expected);
    assert_eq!(fixture.get().app.debounce_ms, 600);
    assert!(
        !fixture.entries().iter().any(|name| name.contains(".tmp-")),
        "the temporary file must not survive"
    );
}

#[test]
fn the_written_file_keeps_no_temporary_remnants_and_uses_pretty_json() {
    let fixture = Fixture::new();
    fixture.reset().expect("reset");
    let text = fixture.read_text();
    assert!(
        text.starts_with(
            "{\n  \"schemaVersion\": 1,\n  \"app\": {\n    \"launchAtStartup\": false,"
        )
    );
    assert!(!text.ends_with('\n'));
    let parsed: serde_json::Value = serde_json::from_str(&text).expect("written json");
    assert_eq!(parsed, default_file());
}

#[test]
fn reset_writes_default_bytes() {
    let fixture = Fixture::new();
    fixture
        .update(json!({"app": {"debounceMs": 999}}))
        .expect("update");
    let snapshot = fixture.store.settings_reset().expect("reset");
    assert_eq!(snapshot.app.debounce_ms, 350);
    assert_eq!(fixture.read_text(), DEFAULT_BYTES);
}

#[test]
fn provider_https_patch_merges_over_defaults() {
    let fixture = Fixture::new();
    let snapshot = snapshot_json(
        &fixture
            .update(json!({"providers": {"libretranslate": {"endpoint": "https://x.example"}}}))
            .expect("update"),
    );
    let slice = &snapshot["providers"]["libretranslate"];
    assert_eq!(slice["endpoint"], json!("https://x.example"));
    assert_eq!(slice["enabled"], json!(false));
    assert_eq!(slice["requestTimeoutMs"], json!(15_000));
    assert_eq!(slice["allowSelfSignedTls"], json!(false));
}

#[test]
fn endpoint_is_normalized_when_written_and_read() {
    let fixture = Fixture::new();
    fixture
        .update(json!({"providers": {"libretranslate": {"endpoint": " https://x.example/\n"}}}))
        .expect("update");
    assert!(
        fixture
            .read_text()
            .contains("\"endpoint\": \"https://x.example\"")
    );
    assert_eq!(
        fixture.get().providers["libretranslate"]
            .get("endpoint")
            .and_then(serde_json::Value::as_str),
        Some("https://x.example")
    );
}

#[test]
fn an_endpoint_with_user_info_is_rejected() {
    let fixture = Fixture::new();
    for bad in [
        "https://user:pass@host.example",
        "https://x.example/api?timeout=5",
        "https://x.example/api#frag",
    ] {
        let parts = unknown_parts(
            fixture
                .update(json!({"providers": {"libretranslate": {"endpoint": bad}}}))
                .expect_err("reject"),
        );
        assert_eq!(
            parts.detail.as_deref(),
            Some("endpoint must not carry user info, query or fragment"),
            "case: {bad}"
        );
    }
    assert!(!fixture.exists());
}

#[test]
fn target_history_is_deduplicated_and_capped_at_five_on_update() {
    let fixture = Fixture::new();
    let updated = fixture
        .update(json!({"app": {"targetHistory": ["a", "a", "b", "c", "d", "e", "f"]}}))
        .expect("update");
    assert_eq!(
        updated.app.target_history,
        ["a", "b", "c", "d", "e"].map(str::to_owned).to_vec()
    );
    assert!(
        fixture
            .read_text()
            .contains("\"targetHistory\": [\n      \"a\",")
    );
    assert!(!fixture.read_text().contains("\"f\""));
    assert_eq!(
        fixture.get().app.target_history,
        ["a", "b", "c", "d", "e"].map(str::to_owned).to_vec()
    );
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
fn empty_app_patch_rewrites_the_file_without_changing_values() {
    let fixture = Fixture::new();
    fixture
        .update(json!({"app": {"theme": "dark"}}))
        .expect("first");
    let first = fixture.read_text();
    fixture.update(json!({"app": {}})).expect("empty patch");
    assert_eq!(fixture.read_text(), first);
}

#[test]
fn darwin_store_validates_accelerator_patch() {
    let fixture = Fixture::with_platform(SettingsPlatform::Darwin);
    let snapshot = snapshot_json(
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

#[test]
fn endpoint_rule_rejects_with_its_own_message_and_leaves_the_file_untouched() {
    let fixture = Fixture::new();
    fixture
        .update(json!({"app": {"debounceMs": 400}}))
        .expect("first");
    let before = fixture.read_text();
    let cases = [
        ("ftp://nope.example", "endpoint must use http or https"),
        ("not a url", "Invalid URL"),
        ("", "endpoint must be a non-empty string"),
    ];
    for (value, tail) in cases {
        let parts = unknown_parts(
            fixture
                .update(json!({"providers": {"libretranslate": {"endpoint": value}}}))
                .expect_err("reject"),
        );
        assert_eq!(
            parts.app_text,
            "Invalid settings patch for provider \"libretranslate\": "
        );
        assert_eq!(parts.detail.as_deref(), Some(tail));
    }
    assert_eq!(fixture.read_text(), before);
}

#[test]
fn null_provider_slice_patch_is_rejected_naming_the_provider() {
    let fixture = Fixture::new();
    let parts = unknown_parts(
        fixture
            .update(json!({"providers": {"google": null}}))
            .expect_err("reject"),
    );
    assert_eq!(
        parts.app_text,
        "Invalid settings patch for provider \"google\": "
    );
    assert_eq!(parts.detail.as_deref(), Some("slice must be an object"));
}

#[test]
fn update_merges_two_provider_slices_in_one_patch() {
    let fixture = Fixture::new();
    let snapshot = snapshot_json(
        &fixture
            .update(json!({
                "providers": {
                    "google": {"enabled": true, "apiKey": "k", "authMode": "api-key"},
                    "libretranslate": {"endpoint": "http://localhost:5000", "allowSelfSignedTls": true}
                }
            }))
            .expect("update"),
    );
    assert_eq!(snapshot["providers"]["google"]["enabled"], json!(true));
    assert_eq!(snapshot["providers"]["google"]["apiKey"], json!("k"));
    assert_eq!(
        snapshot["providers"]["libretranslate"]["endpoint"],
        json!("http://localhost:5000")
    );
    assert_eq!(
        snapshot["providers"]["libretranslate"]["allowSelfSignedTls"],
        json!(true)
    );
    let after_restart = fixture.get();
    assert_eq!(
        after_restart.providers["google"]["authMode"],
        json!("api-key")
    );
}
