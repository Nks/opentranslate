mod ffi_support;

use std::sync::Arc;

use ffi_support::{EventRecorder, open_core};
use opentranslate_core::error::CoreError;
use opentranslate_core::types::settings::{CloseBehavior, HistoryRetentionMode, Theme};
use opentranslate_ffi::CoreObject;
use opentranslate_ffi::records::{
    FfiHistoryAddRequest, FfiHistoryDeleteRequest, FfiHistoryListRequest, FfiHistorySearchRequest,
    FfiHistoryToggleRequest, FfiSecretsSetRequest, FfiSecretsTestRequest, FfiSettingsPatch,
};

#[test]
fn settings_round_trip_keeps_unknown_maps_as_json_text_and_fires_events() {
    let recorder = Arc::new(EventRecorder::default());
    let (_temp, core) = open_core("settings", Arc::clone(&recorder));
    let runtime = tokio::runtime::Runtime::new().expect("runtime for the async surface");

    let snapshot = runtime
        .block_on(core.settings_get())
        .expect("defaults read");
    assert_eq!(snapshot.app.debounce_ms, 350.0);
    assert_eq!(snapshot.app.theme, Theme::System);
    assert_eq!(
        snapshot.app.history_retention_mode,
        HistoryRetentionMode::Forever
    );
    assert_eq!(snapshot.app.close_behavior, CloseBehavior::Ask);
    assert_eq!(snapshot.app.unknown, "{}");

    let updated = runtime
        .block_on(core.settings_update(FfiSettingsPatch {
            app: Some(r#"{"debounceMs":600,"betaFlag":true}"#.to_owned()),
            providers: None,
        }))
        .expect("patched");
    assert_eq!(updated.app.debounce_ms, 600.0);
    assert_eq!(updated.app.unknown, r#"{"betaFlag":true}"#);
    let providers: serde_json::Value =
        serde_json::from_str(&updated.providers).expect("providers json");
    assert_eq!(
        providers["libretranslate"]["endpoint"],
        "https://libretranslate.com"
    );

    let event_lines = recorder.events();
    assert_eq!(event_lines.len(), 3);
    assert_eq!(event_lines[0], "shortcuts CommandOrControl+C+C true");
    assert_eq!(event_lines[2], "close ask");

    let cancelled = runtime
        .block_on(core.pick_credentials_file(None, None))
        .expect("cancel never fails");
    assert_eq!(cancelled.file_path, None);
    assert!(cancelled.validation.is_none());

    let reset = runtime.block_on(core.settings_reset()).expect("reset");
    assert_eq!(reset.app.debounce_ms, 350.0);
}

#[test]
fn invalid_settings_patch_json_throws_the_unknown_error() {
    let recorder = Arc::new(EventRecorder::default());
    let (_temp, core) = open_core("patch", recorder);
    let runtime = tokio::runtime::Runtime::new().expect("runtime for the async surface");

    let error = runtime
        .block_on(core.settings_update(FfiSettingsPatch {
            app: Some("{not json".to_owned()),
            providers: None,
        }))
        .expect_err("bad json rejected at the boundary");
    let CoreError::Unknown(parts) = &error else {
        panic!("unknown expected, got {error:?}");
    };
    assert_eq!(error.category_id(), "unknown");
    assert_eq!(parts.name, "Error");
    assert_eq!(parts.app_text, "Invalid settings patch JSON at app: ");
    assert!(parts.detail.is_some());
    assert_eq!(
        parts.message,
        format!(
            "{}{}",
            parts.app_text,
            parts.detail.as_deref().expect("detail")
        )
    );
}

#[test]
fn an_overly_deep_settings_patch_json_throws_the_unknown_error() {
    let recorder = Arc::new(EventRecorder::default());
    let (_temp, core) = open_core("patch-deep", recorder);
    let runtime = tokio::runtime::Runtime::new().expect("runtime for the async surface");

    let deep = format!("{}null{}", "{\"a\":".repeat(130), "}".repeat(130));
    let error = runtime
        .block_on(core.settings_update(FfiSettingsPatch {
            app: Some(deep),
            providers: None,
        }))
        .expect_err("depth past the serde_json limit rejected at the boundary");
    let CoreError::Unknown(parts) = &error else {
        panic!("unknown expected, got {error:?}");
    };
    assert_eq!(error.category_id(), "unknown");
    assert_eq!(parts.name, "Error");
    assert_eq!(parts.app_text, "Invalid settings patch JSON at app: ");
    assert!(parts.detail.is_some());
}

#[test]
fn secrets_round_trip_stores_and_reports_presence_only() {
    let recorder = Arc::new(EventRecorder::default());
    let (_temp, core) = open_core("secrets", recorder);
    let runtime = tokio::runtime::Runtime::new().expect("runtime for the async surface");

    let stored = runtime
        .block_on(core.secrets_set(FfiSecretsSetRequest {
            provider_id: "libretranslate".to_owned(),
            secret: "test-secret-value".to_owned(),
        }))
        .expect("stored");
    assert!(stored.stored);
    assert!(
        !stored.ephemeral,
        "the in-memory test vault stands in for a real store"
    );

    let tested = runtime
        .block_on(core.secrets_test(FfiSecretsTestRequest {
            provider_id: "libretranslate".to_owned(),
        }))
        .expect("tested");
    assert!(tested.present);

    let absent = runtime
        .block_on(core.secrets_test(FfiSecretsTestRequest {
            provider_id: "google".to_owned(),
        }))
        .expect("absent");
    assert!(!absent.present);
}

#[test]
fn the_test_vault_constructor_rejects_the_os_keystore_even_after_reopen() {
    let recorder = Arc::new(EventRecorder::default());
    let (temp, core) = open_core("vault-isolation", Arc::clone(&recorder));
    let runtime = tokio::runtime::Runtime::new().expect("runtime for the async surface");

    let stored = runtime
        .block_on(core.secrets_set(FfiSecretsSetRequest {
            provider_id: "libretranslate".to_owned(),
            secret: "test-secret-value".to_owned(),
        }))
        .expect("stored in memory");
    assert!(stored.stored);

    drop(core);
    let reopened = CoreObject::new_with_test_vault(temp.path_text(), recorder)
        .expect("core rebuilt over the same data dir");
    let after_reopen = runtime
        .block_on(reopened.secrets_test(FfiSecretsTestRequest {
            provider_id: "libretranslate".to_owned(),
        }))
        .expect("tested after reopen");
    assert!(
        !after_reopen.present,
        "secret material written through the test vault lives only in the first process"
    );
}

#[test]
fn history_round_trip_adds_lists_searches_toggles_deletes_and_clears() {
    let recorder = Arc::new(EventRecorder::default());
    let (_temp, core) = open_core("history", recorder);
    let runtime = tokio::runtime::Runtime::new().expect("runtime for the async surface");

    let added = runtime
        .block_on(core.history_add(FfiHistoryAddRequest {
            source_text: "Hello".to_owned(),
            translated_text: "Hola".to_owned(),
            source_language_code: "en".to_owned(),
            target_language_code: "es".to_owned(),
            provider: "libretranslate".to_owned(),
        }))
        .expect("added")
        .expect("history enabled");
    assert_eq!(added.id.len(), 36);
    assert_eq!(added.id.chars().nth(14), Some('4'));
    assert_eq!(added.created_at.len(), 24);
    assert!(added.created_at.ends_with('Z'));
    assert_eq!(added.source_text, "Hello");

    let listed = runtime
        .block_on(core.history_list(FfiHistoryListRequest {
            limit: None,
            offset: None,
        }))
        .expect("listed");
    assert_eq!(listed.len(), 1);

    let whole_paging = runtime
        .block_on(core.history_list(FfiHistoryListRequest {
            limit: Some(1.0),
            offset: Some(0.0),
        }))
        .expect("whole numbers page");
    assert_eq!(whole_paging.len(), 1);

    let found = runtime
        .block_on(core.history_search(FfiHistorySearchRequest {
            query: "ell".to_owned(),
            limit: None,
        }))
        .expect("searched");
    assert_eq!(found.len(), 1);
    let missed = runtime
        .block_on(core.history_search(FfiHistorySearchRequest {
            query: "zzz".to_owned(),
            limit: None,
        }))
        .expect("searched");
    assert!(missed.is_empty());

    runtime
        .block_on(core.history_toggle(FfiHistoryToggleRequest { enabled: false }))
        .expect("toggled off");
    let suppressed = runtime
        .block_on(core.history_add(FfiHistoryAddRequest {
            source_text: "Bye".to_owned(),
            translated_text: "Goodbye".to_owned(),
            source_language_code: "en".to_owned(),
            target_language_code: "es".to_owned(),
            provider: "libretranslate".to_owned(),
        }))
        .expect("disabled add");
    assert!(suppressed.is_none());
    runtime
        .block_on(core.history_toggle(FfiHistoryToggleRequest { enabled: true }))
        .expect("toggled on");

    runtime
        .block_on(core.history_delete(FfiHistoryDeleteRequest { id: added.id }))
        .expect("deleted");
    let after_delete = runtime
        .block_on(core.history_list(FfiHistoryListRequest {
            limit: None,
            offset: None,
        }))
        .expect("listed");
    assert!(after_delete.is_empty());

    runtime.block_on(core.history_clear()).expect("cleared");
}

#[test]
fn history_paging_rejects_numbers_that_are_not_whole_u32_bounds() {
    let recorder = Arc::new(EventRecorder::default());
    let (_temp, core) = open_core("paging", recorder);
    let runtime = tokio::runtime::Runtime::new().expect("runtime for the async surface");

    for bad_limit in [Some(2.5), Some(-1.0), Some(4_294_967_296.0), Some(f64::NAN)] {
        let error = runtime
            .block_on(core.history_list(FfiHistoryListRequest {
                limit: bad_limit,
                offset: None,
            }))
            .expect_err("fractional, negative, oversized and NaN limits are rejected");
        assert_eq!(error.category_id(), "unknown");
        assert_eq!(error.error_name(), "Error");
        assert_eq!(
            error.parts().app_text,
            "Invalid history request: limit must be a whole number from 0 to 4294967295: "
        );
    }
    let offset_error = runtime
        .block_on(core.history_list(FfiHistoryListRequest {
            limit: None,
            offset: Some(1.5),
        }))
        .expect_err("fractional offsets are rejected");
    assert_eq!(
        offset_error.parts().app_text,
        "Invalid history request: offset must be a whole number from 0 to 4294967295: "
    );
    let search_limit_error = runtime
        .block_on(core.history_search(FfiHistorySearchRequest {
            query: "ell".to_owned(),
            limit: Some(-2.0),
        }))
        .expect_err("negative search limits are rejected");
    assert_eq!(
        search_limit_error.parts().app_text,
        "Invalid history request: limit must be a whole number from 0 to 4294967295: "
    );
}
