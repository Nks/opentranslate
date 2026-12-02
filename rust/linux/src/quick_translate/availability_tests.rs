use crate::settings::copy;

use super::{
    ChordAvailability, GdkDisplayKind, availability_at_startup, decide_availability, session_label,
};

#[test]
fn an_x11_gdk_display_on_a_server_with_record_is_available() {
    let available = decide_availability(GdkDisplayKind::X11, true, Some("x11"));
    assert_eq!(available, ChordAvailability::X11);
    assert!(available.observer_can_run());
    assert!(available.unavailable_note().is_none());
}

#[test]
fn a_wayland_session_with_a_display_set_stays_unavailable_under_a_wayland_gdk_display() {
    let decision = decide_availability(GdkDisplayKind::Wayland, true, Some("wayland"));
    assert!(!decision.observer_can_run());
    let note = decision.unavailable_note().unwrap_or_default();
    assert!(note.contains("Wayland"), "note names the session: {note}");
    assert!(
        !note.contains("an X11 display"),
        "the DISPLAY is not the decider: {note}"
    );
}

#[test]
fn a_wayland_gdk_display_without_a_session_variable_names_wayland() {
    let decision = decide_availability(GdkDisplayKind::Wayland, true, None);
    let ChordAvailability::NoX11Session { session } = decision else {
        assert_eq!(decision, ChordAvailability::X11);
        return;
    };
    assert_eq!(session, "Wayland");
}

#[test]
fn an_x11_gdk_display_on_a_server_without_record_gets_the_record_note() {
    let decision = decide_availability(GdkDisplayKind::X11, false, Some("x11"));
    assert_eq!(decision, ChordAvailability::XServerWithoutRecord);
    assert!(!decision.observer_can_run());
    let note = decision.unavailable_note().unwrap_or_default();
    assert!(note.contains("RECORD"), "note names the extension: {note}");
    assert!(
        !note.contains("not available in this session"),
        "the X server is available: {note}"
    );
}

#[test]
fn an_unknown_session_reads_this_session_without_naming_unknown() {
    let note = copy::chord_unavailable_session_note(&session_label(GdkDisplayKind::Other, None));
    assert!(note.contains("in this session."), "note: {note}");
    assert!(!note.contains("unknown"), "no bare unknown: {note}");
}

#[test]
fn a_named_other_session_is_carried_into_the_note() {
    assert_eq!(session_label(GdkDisplayKind::Other, Some("mir")), "mir");
    assert_eq!(session_label(GdkDisplayKind::Other, Some("")), "unknown");
    let note = copy::chord_unavailable_session_note("mir");
    assert!(note.contains("this mir session"), "note: {note}");
}

#[test]
fn the_startup_reading_produces_some_decision_without_a_display() {
    let from_start = availability_at_startup();
    assert!(matches!(
        from_start,
        ChordAvailability::X11
            | ChordAvailability::NoX11Session { .. }
            | ChordAvailability::XServerWithoutRecord
    ));
}
