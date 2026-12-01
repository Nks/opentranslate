mod secrets_harness;

use opentranslate_core::CoreError;
use secrets_harness::{
    START_ISO, name_and_category, persisted_harness, read_log, set_input, test_input,
};
use serde_json::json;

fn assert_rejection(error: &CoreError, text: &str, case: &str) {
    let (name, category) = name_and_category(error);
    assert_eq!(
        (name.as_str(), category),
        ("Error", "unknown"),
        "case: {case}"
    );
    assert_eq!(error.parts().app_text, text, "case: {case}");
    assert_eq!(error.parts().message, text, "case: {case}");
    assert_eq!(error.parts().detail, None, "case: {case}");
}

#[test]
fn unknown_and_empty_ids_reject_on_both_channels_and_create_nothing() {
    for provider_id in ["bogus", ""] {
        let h = persisted_harness();
        let set_error = h
            .service
            .secrets_set(&set_input(
                json!({"providerId":provider_id,"secret":"hunter2"}),
            ))
            .unwrap_err();
        assert_rejection(
            &set_error,
            &format!("Unknown provider: {provider_id}"),
            "set",
        );
        let test_error = h
            .service
            .secrets_test(&test_input(json!({"providerId":provider_id})))
            .unwrap_err();
        assert_rejection(
            &test_error,
            &format!("Unknown provider: {provider_id}"),
            "test",
        );
        assert!(!h.dir.has_file(), "provider_id: {provider_id:?}");
        assert_eq!(h.dir.entries(), 0, "provider_id: {provider_id:?}");
        assert_eq!(read_log(&h.reads), Vec::<String>::new());
    }
}

#[test]
fn rejected_ids_never_read_or_rewrite_the_metadata_file() {
    let h = persisted_harness();
    h.service
        .secrets_set(&set_input(
            json!({"providerId":"libretranslate","secret":"s"}),
        ))
        .unwrap();
    let stored = h.dir.file_bytes();
    for provider_id in ["bogus", ""] {
        let expected = format!("Unknown provider: {provider_id}");
        let set_error = h
            .service
            .secrets_set(&set_input(json!({"providerId":provider_id,"secret":"x"})))
            .unwrap_err();
        assert_eq!(set_error.parts().app_text, expected, "case: set");
        let delete_error = h
            .service
            .secrets_set(&set_input(json!({"providerId":provider_id,"secret":""})))
            .unwrap_err();
        assert_eq!(delete_error.parts().app_text, expected, "case: delete");
        let test_error = h
            .service
            .secrets_test(&test_input(json!({"providerId":provider_id})))
            .unwrap_err();
        assert_eq!(test_error.parts().app_text, expected, "case: test");
        assert_eq!(h.dir.file_bytes(), stored, "provider_id: {provider_id:?}");
        assert_eq!(h.dir.entries(), 1, "provider_id: {provider_id:?}");
    }
    assert_eq!(read_log(&h.reads), Vec::<String>::new());
}

#[test]
fn a_rejected_call_does_not_quarantine_a_corrupt_metadata_file() {
    let h = persisted_harness();
    h.dir.write_file("{x");
    let test_error = h
        .service
        .secrets_test(&test_input(json!({"providerId":"bogus"})))
        .unwrap_err();
    assert_rejection(&test_error, "Unknown provider: bogus", "test");
    let set_error = h
        .service
        .secrets_set(&set_input(json!({"providerId":"bogus","secret":"x"})))
        .unwrap_err();
    assert_rejection(&set_error, "Unknown provider: bogus", "set");
    assert_eq!(h.dir.file_bytes(), "{x");
    assert_eq!(h.dir.entries(), 1);
}

#[test]
fn a_registry_id_still_serves_both_channels() {
    let h = persisted_harness();
    let stored = h
        .service
        .secrets_set(&set_input(
            json!({"providerId":"libretranslate","secret":"hunter2"}),
        ))
        .unwrap();
    assert_eq!((stored.stored, stored.ephemeral), (true, false));
    let presence = h
        .service
        .secrets_test(&test_input(json!({"providerId":"libretranslate"})))
        .unwrap();
    assert!(presence.present);
    assert_eq!(presence.last_updated.as_deref(), Some(START_ISO));
    assert!(!h.dir.file_bytes().contains("hunter2"));
    assert_eq!(read_log(&h.reads), Vec::<String>::new());
}
