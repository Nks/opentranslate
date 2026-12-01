use std::time::Duration;

use super::support::{keydown, press_at, press_meta_at, qt_harness};
use crate::core_support::START_MS;

const READ_DELAY: Duration = Duration::from_millis(100);

#[tokio::test]
async fn double_chord_inside_window_fires_once_after_the_delay() {
    let harness = qt_harness(&["Hola"]);
    harness
        .core
        .set_shortcut("CommandOrControl+C+C".to_owned(), true)
        .unwrap();
    keydown(&harness, press_at(&harness.clock, "C", START_MS)).await;
    assert_eq!(harness.events.texts(), Vec::<String>::new());
    assert_eq!(harness.sleeper.slept(), Vec::<Duration>::new());
    keydown(&harness, press_at(&harness.clock, "C", START_MS + 100)).await;
    assert_eq!(harness.events.texts(), vec!["Hola".to_owned()]);
    assert_eq!(harness.sleeper.slept(), vec![READ_DELAY]);
    assert_eq!(harness.clipboard.reads(), 1);
}

#[tokio::test]
async fn double_chord_outside_window_fires_nothing() {
    let harness = qt_harness(&["Hola"]);
    harness
        .core
        .set_shortcut("Ctrl+C+C".to_owned(), true)
        .unwrap();
    keydown(&harness, press_at(&harness.clock, "C", START_MS)).await;
    keydown(&harness, press_at(&harness.clock, "C", START_MS + 501)).await;
    assert_eq!(harness.events.texts(), Vec::<String>::new());
    assert_eq!(harness.sleeper.slept(), Vec::<Duration>::new());
    assert_eq!(harness.clipboard.reads(), 0);
}

#[tokio::test]
async fn consecutive_double_chords_each_read_once() {
    let harness = qt_harness(&["First", "Second"]);
    harness
        .core
        .set_shortcut("Ctrl+C+C".to_owned(), true)
        .unwrap();
    keydown(&harness, press_at(&harness.clock, "C", START_MS)).await;
    keydown(&harness, press_at(&harness.clock, "C", START_MS + 50)).await;
    assert_eq!(harness.events.texts(), vec!["First".to_owned()]);
    keydown(&harness, press_at(&harness.clock, "C", START_MS + 1000)).await;
    keydown(&harness, press_at(&harness.clock, "C", START_MS + 1050)).await;
    assert_eq!(
        harness.events.texts(),
        vec!["First".to_owned(), "Second".to_owned()]
    );
    assert_eq!(harness.sleeper.slept(), vec![READ_DELAY, READ_DELAY]);
    assert_eq!(harness.clipboard.reads(), 2);
}

#[tokio::test]
async fn single_chord_fires_on_every_matching_press() {
    let harness = qt_harness(&["One", "Two"]);
    harness
        .core
        .set_shortcut("Ctrl+T".to_owned(), true)
        .unwrap();
    keydown(&harness, press_at(&harness.clock, "T", START_MS)).await;
    keydown(&harness, press_at(&harness.clock, "T", START_MS + 5000)).await;
    assert_eq!(
        harness.events.texts(),
        vec!["One".to_owned(), "Two".to_owned()]
    );
    assert_eq!(harness.sleeper.slept(), vec![READ_DELAY, READ_DELAY]);
}

#[tokio::test]
async fn press_without_the_primary_modifier_never_fires() {
    let harness = qt_harness(&["Hola"]);
    harness
        .core
        .set_shortcut("CommandOrControl+C+C".to_owned(), true)
        .unwrap();
    for at in [START_MS, START_MS + 50, START_MS + 100] {
        keydown(&harness, press_meta_at(&harness.clock, "C", at)).await;
    }
    assert_eq!(harness.events.texts(), Vec::<String>::new());
    assert_eq!(harness.clipboard.reads(), 0);
}
