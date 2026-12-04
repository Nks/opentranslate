use crate::settings::copy;
use crate::settings::ports::{FakePort, OutcomeQueue, SettingsPort};
use crate::settings::state::ProviderTestOutcome;
use crate::settings::test_support::{
    HeldPickPort, app_error, check_response, google_descriptor, harness, pick_response,
    saved_snapshot, secret_set_response, session_with_port,
};
use opentranslate_core::types::providers::ProviderValue;
use opentranslate_core::types::settings::{CredentialProfile, PickFileValidation, Theme};
use std::rc::Rc;

#[test]
fn test_connection_reports_a_typed_outcome_per_core_response() {
    let port = FakePort {
        check_outcomes: OutcomeQueue::new(vec![
            Ok(check_response(3, None)),
            Ok(check_response(
                0,
                Some("google: no access token returned by auth client"),
            )),
            Err(app_error("down")),
        ]),
        ..FakePort::default()
    };
    let harness = harness(port);
    harness.session.test_connection("google");
    assert_eq!(
        harness.state.borrow().test_results["google"],
        ProviderTestOutcome {
            message: copy::test_result_ok(3),
            healthy: true,
        }
    );
    harness.session.test_connection("google");
    assert_eq!(
        harness.state.borrow().test_results["google"],
        ProviderTestOutcome {
            message: "google: no access token returned by auth client".to_owned(),
            healthy: false,
        }
    );
    harness.session.test_connection("google");
    assert_eq!(
        harness.state.borrow().test_results["google"],
        ProviderTestOutcome {
            message: "down".to_owned(),
            healthy: false,
        }
    );
    assert!(harness.state.borrow().testing_provider.is_none());
    assert!(harness.port.update_patches.borrow().is_empty());
    assert!(harness.port.secret_set_requests.borrow().is_empty());
    assert_eq!(harness.port.check_requests.borrow().len(), 3);
}

#[test]
fn a_stored_secret_reaches_the_main_window_and_a_failed_one_does_not() {
    let port = FakePort {
        secret_set_outcomes: OutcomeQueue::new(vec![
            Ok(secret_set_response(false)),
            Ok(secret_set_response(false)),
            Err(app_error("vault unavailable")),
        ]),
        ..FakePort::default()
    };
    let harness = harness(port);
    harness.session.change_secret("google", "apiKey", "k");
    let events = harness.host.take();
    assert!(events.contains(&"secret-saved:google".to_owned()));
    assert!(
        !events
            .iter()
            .any(|event| event.starts_with("settings-saved"))
    );
    harness.session.change_secret("google", "apiKey", "");
    let events = harness.host.take();
    assert!(events.contains(&"secret-saved:google".to_owned()));
    harness.session.change_secret("google", "apiKey", "k");
    let events = harness.host.take();
    assert!(!events.iter().any(|event| event.starts_with("secret-saved")));
    assert!(events.iter().any(|event| event.starts_with("failure:")));
}

#[test]
fn a_secret_answer_lands_while_a_settings_save_still_waits_for_its_answer() {
    let inner = FakePort {
        secret_set_outcomes: OutcomeQueue::new(vec![Ok(secret_set_response(false))]),
        ..FakePort::default()
    };
    let port = Rc::new(crate::settings::test_support::HeldUpdatePort {
        inner,
        ..Default::default()
    });
    let (session, _state, host) = session_with_port(Rc::clone(&port) as Rc<dyn SettingsPort>);
    session.change_theme(Theme::Light);
    session.change_secret("libretranslate", "apiKey", "typed-key");
    let events = host.take();
    assert!(events.contains(&"secret-saved:libretranslate".to_owned()));
    assert!(
        !events
            .iter()
            .any(|event| event.starts_with("settings-saved"))
    );
    let held = port
        .held_updates
        .borrow_mut()
        .pop()
        .expect("held theme save");
    held(Ok(saved_snapshot()));
    let events = host.take();
    assert!(events.contains(&"settings-saved:app".to_owned()));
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
    let google = patches[0]
        .providers
        .get("google")
        .expect("google providers slice");
    assert_eq!(
        google.values["credentialsJsonPath"],
        ProviderValue::text("/x.json")
    );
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
