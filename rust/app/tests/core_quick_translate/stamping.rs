use super::support::{ctrl_press, qt_harness};
use crate::core_support::START_MS;

#[tokio::test]
async fn every_keydown_is_stamped_on_the_clock_at_delivery() {
    let harness = qt_harness(&["Hola"]);
    harness
        .core
        .set_shortcut("Ctrl+C+C".to_owned(), true)
        .unwrap();

    harness.clock.set(START_MS);
    assert!(
        !harness.core.chord_key_down(&ctrl_press("C")),
        "the first press only records the tap"
    );
    harness.clock.set(START_MS + 400);
    assert!(
        harness.core.chord_key_down(&ctrl_press("C")),
        "the second press carries its own delivery stamp, 400 ms inside the window"
    );
    harness.core.chord_clipboard_read().await;
    assert_eq!(harness.events.texts(), vec!["Hola".to_owned()]);
    assert_eq!(harness.clipboard.reads(), 1);

    harness.clock.set(START_MS + 2000);
    assert!(
        !harness.core.chord_key_down(&ctrl_press("C")),
        "after a completed chord the next press records again"
    );
    harness.clock.set(START_MS + 2700);
    assert!(
        !harness.core.chord_key_down(&ctrl_press("C")),
        "700 ms after the previous delivery stamp is outside the window"
    );
    assert_eq!(harness.events.texts(), vec!["Hola".to_owned()]);
    assert_eq!(harness.clipboard.reads(), 1);
}

#[tokio::test]
async fn a_stale_delivery_stamp_cannot_be_borrowed_by_a_later_press() {
    let harness = qt_harness(&["Hola"]);
    harness
        .core
        .set_shortcut("Ctrl+C+C".to_owned(), true)
        .unwrap();
    harness.clock.set(START_MS);
    assert!(!harness.core.chord_key_down(&ctrl_press("C")));
    harness.clock.set(START_MS + 10_000);
    assert!(
        !harness.core.chord_key_down(&ctrl_press("C")),
        "the window is measured between the two delivery stamps"
    );
    harness.clock.set(START_MS + 10_300);
    assert!(
        harness.core.chord_key_down(&ctrl_press("C")),
        "the newest stamp starts the window it must finish in"
    );
}
