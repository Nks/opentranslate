use std::rc::Rc;

use crate::settings::ports::{FakePort, OutcomeQueue, SettingsPort};
use crate::settings::test_support::{
    HeldUpdatePort, saved_snapshot, secret_set_response, session_with_port, write_block_error,
};
use opentranslate_core::types::providers::ProviderValue;
use opentranslate_core::types::settings::{AppSettingsPatch, Theme};

fn app_keys(patch: &AppSettingsPatch) -> Vec<&'static str> {
    let mut keys: Vec<&'static str> = Vec::new();
    if patch.theme.is_some() {
        keys.push("theme");
    }
    if patch.debounce_ms.is_some() {
        keys.push("debounceMs");
    }
    if patch.history_enabled.is_some() {
        keys.push("historyEnabled");
    }
    if patch.history_retention_mode.is_some() {
        keys.push("historyRetentionMode");
    }
    if patch.shortcuts.is_some() {
        keys.push("shortcuts");
    }
    if patch.advanced.is_some() {
        keys.push("advanced");
    }
    if patch.active_provider.is_some() {
        keys.push("activeProvider");
    }
    if patch.target_history.is_some() {
        keys.push("targetHistory");
    }
    keys
}

fn held_port(inner: FakePort) -> Rc<HeldUpdatePort> {
    Rc::new(HeldUpdatePort {
        inner,
        ..Default::default()
    })
}

#[test]
fn a_key_refused_in_a_late_answer_rides_the_next_save_after_that_answer_and_stops_riding() {
    let port = held_port(FakePort {
        update_outcomes: OutcomeQueue::new(vec![
            Err(write_block_error()),
            Ok(saved_snapshot()),
            Ok(saved_snapshot()),
        ]),
        ..FakePort::default()
    });
    let (session, state, host) = session_with_port(Rc::clone(&port) as Rc<dyn SettingsPort>);
    session.change_theme(Theme::Light);
    session.change_debounce(600.0);
    {
        let mut held = port.held_updates.borrow_mut();
        let first = held.remove(0);
        first(Err(write_block_error()));
        let second = held.remove(0);
        second(Ok(saved_snapshot()));
    }
    let _events = host.take();
    assert!(state.borrow().read_only_note.is_none());
    let patches = port.inner.update_patches.borrow();
    assert_eq!(
        app_keys(patches[0].app.as_ref().expect("first app patch")),
        ["theme"]
    );
    assert_eq!(
        app_keys(patches[1].app.as_ref().expect("second app patch")),
        ["debounceMs"]
    );
    drop(patches);
    session.change_history_enabled(false);
    let third_done = port
        .held_updates
        .borrow_mut()
        .pop()
        .expect("third held update");
    third_done(Ok(saved_snapshot()));
    let third_keys = {
        let patches = port.inner.update_patches.borrow();
        app_keys(patches[2].app.as_ref().expect("third app patch"))
    };
    assert!(third_keys.contains(&"theme"));
    assert!(third_keys.contains(&"historyEnabled"));
    session.change_retention(opentranslate_core::types::settings::HistoryRetentionMode::Last30Days);
    let fourth_done = port
        .held_updates
        .borrow_mut()
        .pop()
        .expect("fourth held update");
    fourth_done(Ok(saved_snapshot()));
    let patches = port.inner.update_patches.borrow();
    assert_eq!(
        app_keys(patches[3].app.as_ref().expect("fourth app patch")),
        ["historyRetentionMode"]
    );
}

#[test]
fn a_succeeding_save_then_a_refused_one_keeps_the_refused_key_off_earlier_saves() {
    let port = held_port(FakePort {
        update_outcomes: OutcomeQueue::new(vec![
            Ok(saved_snapshot()),
            Err(write_block_error()),
            Ok(saved_snapshot()),
        ]),
        ..FakePort::default()
    });
    let (session, state, host) = session_with_port(Rc::clone(&port) as Rc<dyn SettingsPort>);
    session.change_debounce(600.0);
    session.change_theme(Theme::Light);
    {
        let mut held = port.held_updates.borrow_mut();
        let first = held.remove(0);
        first(Ok(saved_snapshot()));
        let second = held.remove(0);
        second(Err(write_block_error()));
    }
    let _events = host.take();
    assert_eq!(
        state.borrow().read_only_note.as_deref().expect("note"),
        "Settings can't be saved: the settings file could not be read. /data/settings.json: PermissionDenied"
    );
    assert_eq!(state.borrow().app.theme, Theme::Light);
    session.change_history_enabled(false);
    {
        let patches = port.inner.update_patches.borrow();
        assert_eq!(
            app_keys(patches[0].app.as_ref().expect("first patch")),
            ["debounceMs"]
        );
    }
    let third_done = port
        .held_updates
        .borrow_mut()
        .pop()
        .expect("third held update");
    third_done(Ok(saved_snapshot()));
    let patches = port.inner.update_patches.borrow();
    let third_keys = app_keys(patches[2].app.as_ref().expect("app patch"));
    assert!(third_keys.contains(&"theme"));
    assert!(third_keys.contains(&"historyEnabled"));
}

#[test]
fn two_quick_edits_of_one_entry_keep_the_newer_value_while_answers_arrive_late() {
    let port = held_port(FakePort {
        update_outcomes: OutcomeQueue::new(vec![
            Ok(saved_snapshot()),
            Ok(saved_snapshot()),
            Ok(saved_snapshot()),
        ]),
        ..FakePort::default()
    });
    let (session, state, host) = session_with_port(Rc::clone(&port) as Rc<dyn SettingsPort>);
    session.change_provider_field(
        "libretranslate",
        "endpoint",
        &ProviderValue::text("https://one"),
    );
    session.change_provider_field(
        "libretranslate",
        "endpoint",
        &ProviderValue::text("https://two"),
    );
    assert_eq!(
        state.borrow().slice("libretranslate")["endpoint"],
        ProviderValue::text("https://two")
    );
    {
        let mut held = port.held_updates.borrow_mut();
        let first = held.remove(0);
        first(Ok(saved_snapshot()));
        let second = held.remove(0);
        second(Ok(saved_snapshot()));
    }
    assert_eq!(
        state.borrow().slice("libretranslate")["endpoint"],
        ProviderValue::text("https://two")
    );
    let patches = port.inner.update_patches.borrow();
    let first_fields = patches[0]
        .providers
        .get("libretranslate")
        .expect("providers slice");
    assert_eq!(
        first_fields.values["endpoint"],
        ProviderValue::text("https://one")
    );
    let events = host.take();
    assert_eq!(
        events
            .iter()
            .filter(|event| *event == "settings-saved:provider:libretranslate")
            .count(),
        2
    );
}

#[test]
fn typing_a_key_while_another_save_waits_for_its_answer_still_reaches_the_main_window() {
    let port = held_port(FakePort {
        secret_set_outcomes: OutcomeQueue::new(vec![Ok(secret_set_response(false))]),
        ..FakePort::default()
    });
    let (session, state, host) = session_with_port(Rc::clone(&port) as Rc<dyn SettingsPort>);
    session.change_theme(Theme::Light);
    session.change_secret("google", "apiKey", "typed");
    let events = host.take();
    assert!(events.contains(&"secret-saved:google".to_owned()));
    assert_eq!(state.borrow().typed_secret("google", "apiKey"), "typed");
    assert!(
        !events
            .iter()
            .any(|event| event.starts_with("settings-saved"))
    );
    assert_eq!(port.held_updates.borrow().len(), 1);
}
