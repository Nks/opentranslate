mod ffi_support;

use std::sync::Arc;

use ffi_support::{EventRecorder, open_core};
use opentranslate_core::error::CoreError;
use opentranslate_core::types::settings::{
    AdvancedPatch, AppSettingsPatch, ClearableText, CloseBehavior, HistoryRetentionMode,
    SettingsPatch, Theme,
};
use opentranslate_ffi::CoreObject;
use opentranslate_ffi::records::{
    FfiHistoryAddRequest, FfiHistoryDeleteRequest, FfiHistoryListRequest, FfiHistorySearchRequest,
    FfiHistoryToggleRequest, FfiSecretsSetRequest, FfiSecretsTestRequest,
};

#[test]
fn settings_round_trip_passes_typed_values_and_fires_events() {
    let recorder = Arc::new(EventRecorder::default());
    let (_temp, core) = open_core("settings", Arc::clone(&recorder));
    let runtime = tokio::runtime::Runtime::new().expect("runtime for the async surface");

    let snapshot = runtime
        .block_on(core.settings_get())
        .expect("defaults read");
    assert_eq!(snapshot.app.debounce_ms, 350);
    assert_eq!(snapshot.app.theme, Theme::System);
    assert_eq!(
        snapshot.app.history_retention_mode,
        HistoryRetentionMode::Forever
    );
    assert_eq!(snapshot.app.close_behavior, CloseBehavior::Ask);
    assert_eq!(
        snapshot.providers.libretranslate.endpoint,
        "https://libretranslate.com"
    );

    let updated = runtime
        .block_on(core.settings_update(SettingsPatch {
            app: Some(AppSettingsPatch {
                debounce_ms: Some(600),
                advanced: Some(AdvancedPatch {
                    request_timeout_ms: Some(20_000),
                }),
                ..AppSettingsPatch::default()
            }),
            ..SettingsPatch::default()
        }))
        .expect("patched");
    assert_eq!(updated.app.debounce_ms, 600);
    assert_eq!(updated.app.advanced.request_timeout_ms, 20_000);
    assert_eq!(
        updated.providers.libretranslate.endpoint,
        "https://libretranslate.com"
    );

    let cleared = runtime
        .block_on(core.settings_update(SettingsPatch {
            app: Some(AppSettingsPatch {
                default_target_language: ClearableText::set("es"),
                ..AppSettingsPatch::default()
            }),
            ..SettingsPatch::default()
        }))
        .expect("language set");
    assert_eq!(cleared.app.default_target_language.as_deref(), Some("es"));
    let cleared = runtime
        .block_on(core.settings_update(SettingsPatch {
            app: Some(AppSettingsPatch {
                default_target_language: ClearableText::Clear,
                ..AppSettingsPatch::default()
            }),
            ..SettingsPatch::default()
        }))
        .expect("language cleared");
    assert!(cleared.app.default_target_language.is_none());

    let event_lines = recorder.events();
    assert_eq!(event_lines.len(), 9);
    for set in event_lines.chunks(3) {
        assert_eq!(set[0], "shortcuts CommandOrControl+C+C true");
        assert_eq!(set[2], "close ask");
    }

    let cancelled = runtime
        .block_on(core.pick_credentials_file(None, None))
        .expect("cancel never fails");
    assert_eq!(cancelled.file_path, None);
    assert!(cancelled.validation.is_none());

    let reset = runtime.block_on(core.settings_reset()).expect("reset");
    assert_eq!(reset.app.debounce_ms, 350);
}

#[test]
fn an_out_of_range_milliseconds_patch_is_refused_by_the_store() {
    let recorder = Arc::new(EventRecorder::default());
    let (_temp, core) = open_core("patch", recorder);
    let runtime = tokio::runtime::Runtime::new().expect("runtime for the async surface");

    let error = runtime
        .block_on(core.settings_update(SettingsPatch {
            app: Some(AppSettingsPatch {
                debounce_ms: Some(5001),
                ..AppSettingsPatch::default()
            }),
            ..SettingsPatch::default()
        }))
        .expect_err("cap enforced at the boundary");
    let CoreError::InternalAppError { message } = &error else {
        panic!("internal_app_error expected, got {error:?}");
    };
    assert_eq!(
        message,
        "Invalid settings update at app.debounceMs: must be a whole number of milliseconds from 0 to 5000"
    );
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
            limit: Some(1),
            offset: Some(0),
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
fn history_paging_carries_optional_whole_numbers_unchanged() {
    let recorder = Arc::new(EventRecorder::default());
    let (_temp, core) = open_core("paging", recorder);
    let runtime = tokio::runtime::Runtime::new().expect("runtime for the async surface");

    runtime
        .block_on(core.history_list(FfiHistoryListRequest {
            limit: Some(10),
            offset: Some(0),
        }))
        .expect("u32 paging accepted");
    runtime
        .block_on(core.history_search(FfiHistorySearchRequest {
            query: "ell".to_owned(),
            limit: Some(3),
        }))
        .expect("u32 search limit accepted");
    runtime
        .block_on(core.history_list(FfiHistoryListRequest {
            limit: None,
            offset: None,
        }))
        .expect("absent paging accepted");
}
