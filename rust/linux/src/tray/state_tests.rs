use super::TrayState;

#[test]
fn no_host_means_tray_inactive_even_with_show_tray_on() {
    let state = TrayState::new();
    state.set_show_tray(true);
    assert!(!state.is_active());
    assert!(state.host_note_active());
}

#[test]
fn host_present_with_show_tray_on_makes_tray_active_and_hides_the_note() {
    let state = TrayState::new();
    state.set_show_tray(true);
    state.set_registered(true);
    assert!(state.is_active());
    assert!(!state.host_note_active());
}

#[test]
fn show_tray_off_deactivates_a_registered_host_without_a_note() {
    let state = TrayState::new();
    state.set_registered(true);
    state.set_show_tray(false);
    assert!(!state.is_active());
    assert!(!state.host_note_active());
}

#[test]
fn show_tray_on_toggles_a_registered_host_back_to_active() {
    let state = TrayState::new();
    state.set_registered(true);
    state.set_show_tray(false);
    state.set_show_tray(true);
    assert!(state.is_active());
}

#[test]
fn offline_clears_registration_and_counts_the_event() {
    let state = TrayState::new();
    state.set_registered(true);
    let before = state.offline_events();
    state.record_offline();
    assert!(!state.is_active());
    assert_eq!(state.offline_events(), before + 1);
}

#[test]
fn watcher_online_after_offline_restores_active_state() {
    let state = TrayState::new();
    state.set_registered(true);
    state.record_offline();
    state.set_registered(true);
    assert!(state.is_active());
}

#[test]
fn watch_delivers_each_effective_change() {
    let state = TrayState::new();
    let mut receiver = state.watch();
    state.set_show_tray(true);
    state.set_registered(true);
    assert!(*receiver.borrow_and_update());
    state.set_show_tray(false);
    assert!(receiver.has_changed().unwrap_or_default());
    assert!(!*receiver.borrow_and_update());
}
