mod settings_common;

use opentranslate_core::types::settings::Theme;
use serde_json::json;
use settings_common::{Fixture, unknown_parts};

#[test]
fn update_rejects_debounce_above_the_cap_with_a_plain_field_error() {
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
        Some("must be a whole number of milliseconds from 0 to 5000")
    );
    assert_eq!(parts.name, "Error");
    assert_eq!(
        parts.message,
        "Invalid settings update at app.debounceMs: must be a whole number of milliseconds from 0 to 5000"
    );
    assert!(!fixture.exists());
    assert_eq!(fixture.get().app.debounce_ms, 350);
}

#[test]
fn update_rejects_fractional_milliseconds_as_not_whole() {
    let fixture = Fixture::new();
    for value in [json!(600.5), json!(600.0)] {
        let parts = unknown_parts(
            fixture
                .update(json!({"app": {"debounceMs": value}}))
                .expect_err("reject"),
        );
        assert_eq!(
            parts.app_text,
            "Invalid settings update at app.debounceMs: "
        );
    }
    assert!(!fixture.exists());
}

#[test]
fn update_rejects_a_theme_outside_the_allowed_list_naming_the_field() {
    let fixture = Fixture::new();
    let parts = unknown_parts(
        fixture
            .update(json!({"app": {"theme": "neon"}}))
            .expect_err("reject"),
    );
    assert_eq!(parts.app_text, "Invalid settings update at app.theme: ");
    assert_eq!(
        parts.detail.as_deref(),
        Some("must be system, light or dark")
    );
    assert!(!fixture.exists());
}

#[test]
fn update_rejects_zero_timeouts_below_the_one_millisecond_floor() {
    let fixture = Fixture::new();
    let parts = unknown_parts(
        fixture
            .update(json!({"app": {"advanced": {"requestTimeoutMs": 0}}}))
            .expect_err("reject"),
    );
    assert_eq!(
        parts.app_text,
        "Invalid settings update at app.advanced.requestTimeoutMs: "
    );
    assert_eq!(
        parts.detail.as_deref(),
        Some("must be a whole number of milliseconds greater than 0")
    );
    assert!(!fixture.exists());
}

#[test]
fn partial_nested_shortcuts_merge_field_by_field() {
    let fixture = Fixture::new();
    let snapshot = settings_common::snapshot_json(
        &fixture
            .update(json!({"app": {"shortcuts": {"quickTranslate": "CommandOrControl+Shift+X"}}}))
            .expect("partial patch merges"),
    );
    assert_eq!(
        snapshot["app"]["shortcuts"]["quickTranslate"],
        json!("CommandOrControl+Shift+X")
    );
    assert_eq!(
        snapshot["app"]["shortcuts"]["openMain"],
        json!("CommandOrControl+Shift+T")
    );
    assert_eq!(
        snapshot["app"]["shortcuts"]["quickTranslateEnabled"],
        json!(true)
    );
}

#[test]
fn partial_advanced_and_active_provider_updates_keep_everything_else() {
    let fixture = Fixture::new();
    fixture
        .update(json!({
            "app": {
                "theme": "dark",
                "debounceMs": 600,
                "shortcuts": {"quickTranslate": "Ctrl+Shift+X"},
                "advanced": {"requestTimeoutMs": 30000},
                "activeProvider": {"providerId": "libretranslate", "targetLanguage": "fr"}
            }
        }))
        .expect("setup");
    let advanced_only = fixture
        .update(json!({"app": {"advanced": {"requestTimeoutMs": 45000}}}))
        .expect("advanced patch");
    assert_eq!(advanced_only.app.advanced.request_timeout_ms, 45_000);
    assert_eq!(advanced_only.app.theme, Theme::Dark);
    assert_eq!(advanced_only.app.debounce_ms, 600);
    assert_eq!(advanced_only.app.shortcuts.quick_translate, "Ctrl+Shift+X");
    assert_eq!(
        advanced_only.app.active_provider.provider_id.as_deref(),
        Some("libretranslate")
    );
    let active_provider_only = fixture
        .update(json!({"app": {"activeProvider": {"targetLanguage": "de"}}}))
        .expect("active provider patch");
    assert_eq!(
        active_provider_only
            .app
            .active_provider
            .target_language
            .as_deref(),
        Some("de")
    );
    assert_eq!(
        active_provider_only
            .app
            .active_provider
            .provider_id
            .as_deref(),
        Some("libretranslate")
    );
    assert_eq!(active_provider_only.app.advanced.request_timeout_ms, 45_000);
    let after_restart = fixture.get();
    assert_eq!(after_restart.app.advanced.request_timeout_ms, 45_000);
    assert_eq!(
        after_restart.app.active_provider.target_language.as_deref(),
        Some("de")
    );
}

#[test]
fn bad_accelerator_keeps_its_own_message() {
    let fixture = Fixture::new();
    for bad in [json!("C+C"), json!(""), json!(5)] {
        let parts = unknown_parts(
            fixture
                .update(json!({"app": {"shortcuts": {"quickTranslate": bad}}}))
                .expect_err("reject"),
        );
        assert_eq!(
            parts.app_text,
            "Invalid settings update at app.shortcuts.quickTranslate: "
        );
        assert_eq!(
            parts.detail.as_deref(),
            Some("Invalid quick-translate shortcut accelerator")
        );
    }
    assert!(!fixture.exists());
}

#[test]
fn empty_open_main_is_rejected_naming_the_field() {
    let fixture = Fixture::new();
    let parts = unknown_parts(
        fixture
            .update(json!({"app": {"shortcuts": {"openMain": ""}}}))
            .expect_err("reject"),
    );
    assert_eq!(
        parts.app_text,
        "Invalid settings update at app.shortcuts.openMain: "
    );
    assert_eq!(parts.detail.as_deref(), Some("must be a non-empty string"));
}

#[test]
fn source_selection_rejects_unknown_modes_and_empty_codes() {
    let fixture = Fixture::new();
    let parts = unknown_parts(
        fixture
            .update(json!({"app": {"activeProvider": {"sourceSelection": {"mode": "weird"}}}}))
            .expect_err("reject"),
    );
    assert_eq!(
        parts.app_text,
        "Invalid settings update at app.activeProvider.sourceSelection: "
    );
    assert_eq!(
        parts.detail.as_deref(),
        Some("must be mode auto or explicit")
    );
    let parts = unknown_parts(
        fixture
            .update(json!({"app": {"activeProvider": {"sourceSelection": {"mode": "explicit", "code": ""}}}}))
            .expect_err("reject"),
    );
    assert_eq!(
        parts.detail.as_deref(),
        Some("explicit mode needs a non-empty code")
    );
    assert!(!fixture.exists());
}

#[test]
fn target_history_rejects_empty_strings_and_non_strings() {
    let fixture = Fixture::new();
    for rejected in [json!([""]), json!(["a", 42]), json!("fr")] {
        let parts = unknown_parts(
            fixture
                .update(json!({"app": {"targetHistory": rejected}}))
                .expect_err("reject"),
        );
        assert_eq!(
            parts.app_text,
            "Invalid settings update at app.targetHistory: "
        );
        assert_eq!(
            parts.detail.as_deref(),
            Some("must be an array of non-empty language codes")
        );
    }
    assert!(!fixture.exists());
}
