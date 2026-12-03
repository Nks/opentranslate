mod support;

use std::fs;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use opentranslate_core::HistoryService;
use opentranslate_core::error::CoreError;
use opentranslate_core::types::history::{
    HistoryDeleteRequest, HistoryListRequest, HistorySearchRequest, HistoryToggleRequest,
};
use opentranslate_core::types::settings::{AppSettingsPatch, SettingsPatch};
use support::{
    FakeSettings, FixedClock, START_MS, SeqIds, add_text, base_add, category_of, harness, ids_of,
};

const UNAVAILABLE_APP_TEXT: &str =
    "History is unavailable: the history database could not be opened: ";

fn toggled(enabled: bool) -> SettingsPatch {
    SettingsPatch {
        app: Some(AppSettingsPatch {
            history_enabled: Some(enabled),
            ..AppSettingsPatch::default()
        }),
        ..SettingsPatch::default()
    }
}

fn every_channel_fails(service: &HistoryService) -> Vec<CoreError> {
    vec![
        service
            .history_add(&base_add())
            .expect_err("add fails while unavailable"),
        service
            .history_list(&HistoryListRequest::default())
            .expect_err("list fails while unavailable"),
        service
            .history_search(&HistorySearchRequest {
                query: "x".to_owned(),
                limit: None,
            })
            .expect_err("search fails while unavailable"),
        service
            .history_delete(&HistoryDeleteRequest { id: "x".to_owned() })
            .expect_err("delete fails while unavailable"),
        service
            .history_clear()
            .expect_err("clear fails while unavailable"),
        service
            .history_toggle(&HistoryToggleRequest { enabled: true })
            .expect_err("toggle fails while unavailable"),
    ]
}

#[test]
fn add_returns_none_while_disabled_and_reads_settings_first() {
    let h = harness(false, "forever");
    assert!(
        h.service
            .history_add(&base_add())
            .expect("disabled add answers")
            .is_none()
    );
    assert_eq!(h.settings.loads.load(Ordering::SeqCst), 1);
    let rows = h
        .service
        .history_list(&HistoryListRequest::default())
        .expect("list answers");
    assert_eq!(rows, Vec::new());
    assert!(h.settings.patches.lock().unwrap().is_empty());
}

#[test]
fn toggle_writes_the_flag_then_gates_add_and_untouched_channels() {
    let h = harness(true, "forever");
    add_text("kept", 0, &h);
    h.service
        .history_toggle(&HistoryToggleRequest { enabled: false })
        .expect("toggle answers");
    assert_eq!(
        h.settings.patches.lock().unwrap().clone(),
        vec![toggled(false)]
    );
    assert!(
        h.service
            .history_add(&base_add())
            .expect("gated add answers")
            .is_none()
    );
    let rows = h
        .service
        .history_list(&HistoryListRequest::default())
        .expect("list answers");
    assert_eq!(ids_of(&rows).len(), 1);
    h.service
        .history_search(&HistorySearchRequest {
            query: "kept".to_owned(),
            limit: None,
        })
        .expect("search answers");
    h.service.history_clear().expect("clear answers");
    let cleared = h
        .service
        .history_list(&HistoryListRequest::default())
        .expect("list answers");
    assert_eq!(cleared, Vec::new());
    assert_eq!(
        h.settings.patches.lock().unwrap().len(),
        1,
        "clear and list must not touch settings"
    );
}

#[test]
fn toggling_the_flag_back_reopens_add() {
    let h = harness(true, "forever");
    h.service
        .history_toggle(&HistoryToggleRequest { enabled: false })
        .expect("off");
    h.service
        .history_toggle(&HistoryToggleRequest { enabled: true })
        .expect("on");
    assert!(
        h.service
            .history_add(&base_add())
            .expect("add answers")
            .is_some()
    );
    assert_eq!(
        h.settings.patches.lock().unwrap().clone(),
        vec![toggled(false), toggled(true)]
    );
}

#[test]
fn a_missing_data_folder_is_created_owner_only_and_history_works_from_the_first_run() {
    let dir = tempfile::tempdir().expect("tempdir for the new data folder");
    let fresh = dir.path().join("app-data");
    let settings = Arc::new(FakeSettings::new(true, "forever"));
    let service = HistoryService::new(
        &fresh,
        settings.clone(),
        Arc::new(FixedClock::new(START_MS)),
        Arc::new(SeqIds::default()),
    );
    assert!(
        service
            .history_add(&base_add())
            .expect("add works on the first run")
            .is_some(),
        "a missing data folder must not block history on the first run"
    );
    let rows = service
        .history_list(&HistoryListRequest::default())
        .expect("list answers");
    assert_eq!(rows.len(), 1);
    assert!(fresh.is_dir());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&fresh)
                .expect("folder stat")
                .permissions()
                .mode()
                & 0o777,
            0o700,
            "the first run creates the data folder owner-only"
        );
        assert_eq!(
            std::fs::metadata(fresh.join("history.db"))
                .expect("database stat")
                .permissions()
                .mode()
                & 0o777,
            0o600,
            "the first run creates the database owner-only"
        );
    }
    assert!(settings.patches.lock().unwrap().is_empty());
}

#[test]
fn a_data_folder_blocked_by_a_file_gates_every_channel() {
    let dir = tempfile::tempdir().expect("tempdir for the blocked data folder");
    let blocked = dir.path().join("app-data");
    fs::write(&blocked, "not a folder").expect("a file in the data folder place");
    let settings = Arc::new(FakeSettings::new(true, "forever"));
    let service = HistoryService::new(
        &blocked,
        settings.clone(),
        Arc::new(FixedClock::new(START_MS)),
        Arc::new(SeqIds::default()),
    );
    let failures = every_channel_fails(&service);
    assert_eq!(failures.len(), 6);
    for error in &failures {
        assert_eq!(category_of(error), "internal_app_error");
        assert!(error.message().starts_with(UNAVAILABLE_APP_TEXT));
        assert!(
            error
                .message()
                .strip_prefix(UNAVAILABLE_APP_TEXT)
                .is_some_and(|cause| !cause.is_empty()),
            "message carries the cause after the app text: {}",
            error.message()
        );
    }
    assert!(settings.patches.lock().unwrap().is_empty());
}

#[test]
fn a_damaged_database_file_stays_untouched_and_gates_every_channel() {
    let dir = tempfile::tempdir().expect("tempdir for the damaged database");
    let damaged: &[u8] = b"this is not a database";
    fs::write(dir.path().join("history.db"), damaged).expect("damaged file written");
    let settings = Arc::new(FakeSettings::new(true, "forever"));
    let service = HistoryService::new(
        dir.path(),
        settings.clone(),
        Arc::new(FixedClock::new(START_MS)),
        Arc::new(SeqIds::default()),
    );
    for error in every_channel_fails(&service) {
        assert_eq!(category_of(&error), "internal_app_error");
        assert!(
            error
                .message()
                .strip_prefix(UNAVAILABLE_APP_TEXT)
                .is_some_and(|cause| !cause.is_empty()),
            "message carries the cause after the app text: {}",
            error.message()
        );
    }
    assert_eq!(
        fs::read(dir.path().join("history.db")).expect("file still readable"),
        damaged,
        "the damaged file must survive untouched"
    );
    assert!(settings.patches.lock().unwrap().is_empty());
}
