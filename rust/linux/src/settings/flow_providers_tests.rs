use std::rc::Rc;

use crate::settings::copy;
use crate::settings::ports::{FakePort, OutcomeQueue, SettingsPort};
use crate::settings::test_support::{
    HeldPickPort, app_error, google_descriptor, harness, pick_response, saved_snapshot,
    secret_set_response, session_with_port, snapshot_with_active, string, switch_response,
    unknown_error,
};
use opentranslate_core::types::settings::{CredentialProfile, PickFileValidation};
use serde_json::Value;

#[test]
fn active_provider_field_change_replaces_slice_and_reapplies_the_adapter() {
    let port = FakePort {
        get_outcome: OutcomeQueue::new(vec![Ok(snapshot_with_active(Some("google")))]),
        update_outcomes: OutcomeQueue::new(vec![Ok(snapshot_with_active(Some("google")))]),
        switch_outcomes: OutcomeQueue::new(vec![Ok(switch_response(2, None))]),
        ..FakePort::default()
    };
    let harness = harness(port);
    harness.session.load();
    let _ignored = harness.host.take();
    harness
        .session
        .change_provider_field("google", "projectId", &string("proj"));
    let patches = harness.port.update_patches.borrow();
    let Value::Object(providers) = patches[0].providers.as_ref().expect("providers patch") else {
        panic!("providers object");
    };
    let Value::Object(google) = &providers["google"] else {
        panic!("google slice object");
    };
    assert_eq!(google.len(), 1);
    assert_eq!(google["projectId"], "proj");
    assert_eq!(
        harness.port.switch_requests.borrow().as_slice(),
        ["google".to_owned()]
    );
    let events = harness.host.take();
    assert!(events.contains(&"reload".to_owned()));
    assert!(!events.iter().any(|event| event.starts_with("failure:")));
}

#[test]
fn inactive_provider_edit_never_reapplies_nor_reloads_but_enabled_reloads() {
    let port = FakePort {
        update_outcomes: OutcomeQueue::new(vec![Ok(saved_snapshot()), Ok(saved_snapshot())]),
        ..FakePort::default()
    };
    let harness = harness(port);
    harness
        .session
        .change_provider_field("libretranslate", "endpoint", &string("https://x"));
    assert!(harness.port.switch_requests.borrow().is_empty());
    assert!(!harness.host.take().contains(&"reload".to_owned()));
    harness
        .session
        .change_provider_field("libretranslate", "enabled", &Value::Bool(true));
    assert!(harness.port.switch_requests.borrow().is_empty());
    assert!(harness.host.take().contains(&"reload".to_owned()));
}

#[test]
fn test_connection_reports_ok_error_or_thrown_text() {
    let port = FakePort {
        switch_outcomes: OutcomeQueue::new(vec![
            Ok(switch_response(3, None)),
            Ok(switch_response(
                0,
                Some("google: no access token returned by auth client"),
            )),
            Err(app_error("[endpoint_unreachable] AppError: down")),
        ]),
        ..FakePort::default()
    };
    let harness = harness(port);
    harness.session.test_connection("google");
    assert_eq!(
        harness.state.borrow().test_results["google"],
        copy::test_result_ok(3)
    );
    harness.session.test_connection("google");
    assert_eq!(
        harness.state.borrow().test_results["google"],
        "google: no access token returned by auth client"
    );
    harness.session.test_connection("google");
    assert_eq!(
        harness.state.borrow().test_results["google"],
        "[endpoint_unreachable] AppError: down"
    );
    assert!(harness.state.borrow().testing_provider.is_none());
}

#[test]
fn every_keystroke_sets_the_full_text_and_an_empty_text_reaches_the_core() {
    let port = FakePort {
        secret_set_outcomes: OutcomeQueue::new(vec![
            Ok(secret_set_response(false)),
            Ok(secret_set_response(false)),
            Ok(secret_set_response(false)),
            Ok(secret_set_response(false)),
        ]),
        ..FakePort::default()
    };
    let harness = harness(port);
    harness.session.change_secret("google", "apiKey", "a");
    harness.session.change_secret("google", "apiKey", "ab");
    harness.session.change_secret("google", "apiKey", "abc");
    harness.session.change_secret("google", "apiKey", "");
    assert_eq!(
        harness.port.secret_set_requests.borrow().as_slice(),
        [
            ("google".to_owned(), "a".to_owned()),
            ("google".to_owned(), "ab".to_owned()),
            ("google".to_owned(), "abc".to_owned()),
            ("google".to_owned(), String::new()),
        ]
    );
    assert_eq!(harness.state.borrow().typed_secret("google", "apiKey"), "");
}

#[test]
fn ephemeral_secret_storage_shows_the_session_only_note() {
    let port = FakePort {
        secret_set_outcomes: OutcomeQueue::new(vec![Ok(secret_set_response(true))]),
        ..FakePort::default()
    };
    let harness = harness(port);
    harness
        .session
        .change_secret("libretranslate", "apiKey", "k");
    assert!(
        harness
            .state
            .borrow()
            .ephemeral_providers
            .contains("libretranslate")
    );
}

#[test]
fn cancel_keeps_the_field_untouched_and_clears_the_pick_guard() {
    let harness = harness(FakePort::default());
    assert!(harness.session.begin_pick("google", "credentialsJsonPath"));
    harness
        .session
        .finish_pick("google", "credentialsJsonPath", None);
    assert!(harness.port.pick_requests.borrow().is_empty());
    assert!(!harness.state.borrow().any_pick_in_flight());
    assert!(harness.session.begin_pick("google", "credentialsJsonPath"));
    assert!(!harness.session.begin_pick("google", "credentialsJsonPath"));
}

#[test]
fn rejected_picks_store_the_validation_error_and_never_save_the_path() {
    let port = FakePort {
        pick_outcomes: OutcomeQueue::new(vec![
            Ok(pick_response(
                "/x.json",
                Some(PickFileValidation {
                    ok: false,
                    error: Some("File is not valid JSON.".to_owned()),
                }),
            )),
            Ok(pick_response(
                "/y.json",
                Some(PickFileValidation {
                    ok: false,
                    error: None,
                }),
            )),
        ]),
        ..FakePort::default()
    };
    let harness = harness(port);
    harness.session.begin_pick("google", "credentialsJsonPath");
    harness
        .session
        .finish_pick("google", "credentialsJsonPath", Some("/x.json".to_owned()));
    assert_eq!(
        harness
            .state
            .borrow()
            .file_error("google", "credentialsJsonPath")
            .expect("error"),
        "File is not valid JSON."
    );
    harness.session.begin_pick("google", "credentialsJsonPath");
    harness
        .session
        .finish_pick("google", "credentialsJsonPath", Some("/y.json".to_owned()));
    assert_eq!(
        harness
            .state
            .borrow()
            .file_error("google", "credentialsJsonPath")
            .expect("error"),
        copy::FILE_VALIDATION_FAILED
    );
    assert!(harness.port.update_patches.borrow().is_empty());
}

#[test]
fn accepted_pick_stores_the_path_and_sends_the_field_carrying_validate_profile() {
    let port = FakePort {
        descriptors: vec![google_descriptor()],
        get_outcome: OutcomeQueue::new(vec![Ok(saved_snapshot())]),
        update_outcomes: OutcomeQueue::new(vec![Ok(saved_snapshot())]),
        pick_outcomes: OutcomeQueue::new(vec![Ok(pick_response(
            "/x.json",
            Some(PickFileValidation {
                ok: true,
                error: None,
            }),
        ))]),
        ..FakePort::default()
    };
    let harness = harness(port);
    harness.session.load();
    harness.session.begin_pick("google", "credentialsJsonPath");
    harness
        .session
        .finish_pick("google", "credentialsJsonPath", Some("/x.json".to_owned()));
    assert_eq!(
        harness.port.pick_requests.borrow().as_slice(),
        [(
            Some("/x.json".to_owned()),
            Some(CredentialProfile::GoogleServiceAccount)
        )]
    );
    let patches = harness.port.update_patches.borrow();
    let Value::Object(providers) = patches[0].providers.as_ref().expect("providers object") else {
        panic!("providers object");
    };
    assert_eq!(providers["google"]["credentialsJsonPath"], "/x.json");
    assert!(
        harness
            .state
            .borrow()
            .file_error("google", "credentialsJsonPath")
            .is_none()
    );
}

#[test]
fn the_pick_guard_is_held_until_the_core_validation_returns() {
    let port = Rc::new(HeldPickPort::default());
    let (session, state, host) = session_with_port(Rc::clone(&port) as Rc<dyn SettingsPort>);
    assert!(session.begin_pick("google", "credentialsJsonPath"));
    session.finish_pick("google", "credentialsJsonPath", Some("/x.json".to_owned()));
    assert!(state.borrow().any_pick_in_flight());
    assert_eq!(
        state.borrow().picking_field.as_deref(),
        Some("google.credentialsJsonPath")
    );
    let done = port.held_pick.borrow_mut().take().expect("held pick");
    done(Ok(pick_response(
        "/x.json",
        Some(PickFileValidation {
            ok: true,
            error: None,
        }),
    )));
    assert!(!state.borrow().any_pick_in_flight());
    let _events = host.take();
}

#[test]
fn reapply_failure_after_an_ok_save_surfaces_a_toast() {
    let port = FakePort {
        get_outcome: OutcomeQueue::new(vec![Ok(snapshot_with_active(Some("google")))]),
        update_outcomes: OutcomeQueue::new(vec![Ok(snapshot_with_active(Some("google")))]),
        switch_outcomes: OutcomeQueue::new(vec![Err(unknown_error(
            "endpoint must use http or https",
        ))]),
        ..FakePort::default()
    };
    let harness = harness(port);
    harness.session.load();
    let _ignored = harness.host.take();
    harness
        .session
        .change_provider_field("google", "projectId", &string("p"));
    let events = harness.host.take();
    assert!(
        events
            .iter()
            .any(|event| event.contains("endpoint must use http or https"))
    );
}
