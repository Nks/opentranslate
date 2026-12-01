use std::time::Duration;

use super::support::{press_at, press_meta_at, qt_harness, qt_harness_without_clipboard};
use crate::core_support::START_MS;

const READ_DELAY: Duration = Duration::from_millis(100);

#[tokio::test]
async fn double_chord_inside_window_fires_once_after_the_delay() {
    let harness = qt_harness(&["Hola"]);
    harness
        .core
        .set_shortcut("CommandOrControl+C+C".to_owned(), true)
        .unwrap();
    harness
        .core
        .chord_key_down(press_at(&harness.clock, "C", START_MS))
        .await;
    assert_eq!(harness.events.texts(), Vec::<String>::new());
    assert_eq!(harness.sleeper.slept(), Vec::<Duration>::new());
    harness
        .core
        .chord_key_down(press_at(&harness.clock, "C", START_MS + 100))
        .await;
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
    harness
        .core
        .chord_key_down(press_at(&harness.clock, "C", START_MS))
        .await;
    harness
        .core
        .chord_key_down(press_at(&harness.clock, "C", START_MS + 501))
        .await;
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
    harness
        .core
        .chord_key_down(press_at(&harness.clock, "C", START_MS))
        .await;
    harness
        .core
        .chord_key_down(press_at(&harness.clock, "C", START_MS + 50))
        .await;
    assert_eq!(harness.events.texts(), vec!["First".to_owned()]);
    harness
        .core
        .chord_key_down(press_at(&harness.clock, "C", START_MS + 1000))
        .await;
    harness
        .core
        .chord_key_down(press_at(&harness.clock, "C", START_MS + 1050))
        .await;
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
    harness
        .core
        .chord_key_down(press_at(&harness.clock, "T", START_MS))
        .await;
    harness
        .core
        .chord_key_down(press_at(&harness.clock, "T", START_MS + 5000))
        .await;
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
        harness
            .core
            .chord_key_down(press_meta_at(&harness.clock, "C", at))
            .await;
    }
    assert_eq!(harness.events.texts(), Vec::<String>::new());
    assert_eq!(harness.clipboard.reads(), 0);
}

#[tokio::test]
async fn disabled_shortcut_ignores_every_key() {
    let harness = qt_harness(&["Hola"]);
    harness
        .core
        .set_shortcut("Ctrl+C+C".to_owned(), true)
        .unwrap();
    harness
        .core
        .set_shortcut("Ctrl+C+C".to_owned(), false)
        .unwrap();
    harness
        .core
        .chord_key_down(press_at(&harness.clock, "C", START_MS))
        .await;
    harness
        .core
        .chord_key_down(press_at(&harness.clock, "C", START_MS + 10))
        .await;
    assert_eq!(harness.events.texts(), Vec::<String>::new());
    assert_eq!(harness.sleeper.slept(), Vec::<Duration>::new());
    assert_eq!(harness.clipboard.reads(), 0);
}

#[tokio::test]
async fn never_registered_shortcut_ignores_every_key() {
    let harness = qt_harness(&["Hola"]);
    harness
        .core
        .chord_key_down(press_at(&harness.clock, "C", START_MS))
        .await;
    harness
        .core
        .chord_key_down(press_at(&harness.clock, "C", START_MS + 10))
        .await;
    assert_eq!(harness.events.texts(), Vec::<String>::new());
}

#[tokio::test]
async fn failed_set_shortcut_keeps_the_previous_accelerator() {
    let harness = qt_harness(&["Hola"]);
    harness
        .core
        .set_shortcut("Ctrl+C+C".to_owned(), true)
        .unwrap();
    let primary_reason = harness
        .core
        .set_shortcut("Alt+Shift+T".to_owned(), true)
        .err()
        .unwrap_or_default();
    assert_eq!(
        primary_reason,
        "Primary modifier \"alt\" is not supported for the global quick-translate shortcut"
    );
    let parse_reason = harness
        .core
        .set_shortcut("definitely-not-a-shortcut".to_owned(), true)
        .err()
        .unwrap_or_default();
    assert_eq!(
        parse_reason,
        "Shortcut must include at least one modifier and one key"
    );
    harness
        .core
        .chord_key_down(press_at(&harness.clock, "C", START_MS))
        .await;
    harness
        .core
        .chord_key_down(press_at(&harness.clock, "C", START_MS + 100))
        .await;
    assert_eq!(harness.events.texts(), vec!["Hola".to_owned()]);
}

#[tokio::test]
async fn whitespace_only_clipboard_emits_nothing() {
    let harness = qt_harness(&["   \t\n "]);
    harness
        .core
        .set_shortcut("Ctrl+C+C".to_owned(), true)
        .unwrap();
    harness
        .core
        .chord_key_down(press_at(&harness.clock, "C", START_MS))
        .await;
    harness
        .core
        .chord_key_down(press_at(&harness.clock, "C", START_MS + 100))
        .await;
    assert_eq!(harness.events.texts(), Vec::<String>::new());
    assert_eq!(harness.clipboard.reads(), 1);
    assert_eq!(harness.sleeper.slept(), vec![READ_DELAY]);
}

#[tokio::test]
async fn quick_translate_now_reads_at_once_without_the_delay() {
    let harness = qt_harness(&["Hello"]);
    harness.core.quick_translate_now();
    assert_eq!(harness.events.texts(), vec!["Hello".to_owned()]);
    assert_eq!(harness.sleeper.slept(), Vec::<Duration>::new());
    assert_eq!(harness.clipboard.reads(), 1);
}

#[tokio::test]
async fn quick_translate_now_ignores_the_disabled_shortcut() {
    let harness = qt_harness(&["Hello"]);
    harness
        .core
        .set_shortcut("Ctrl+C+C".to_owned(), false)
        .unwrap();
    harness.core.quick_translate_now();
    assert_eq!(harness.events.texts(), vec!["Hello".to_owned()]);
}

#[tokio::test]
async fn missing_clipboard_reads_nothing_and_emits_nothing() {
    let harness = qt_harness_without_clipboard();
    harness
        .core
        .set_shortcut("Ctrl+C+C".to_owned(), true)
        .unwrap();
    harness
        .core
        .chord_key_down(press_at(&harness.clock, "C", START_MS))
        .await;
    harness
        .core
        .chord_key_down(press_at(&harness.clock, "C", START_MS + 100))
        .await;
    harness.core.quick_translate_now();
    assert_eq!(harness.events.texts(), Vec::<String>::new());
    assert_eq!(harness.sleeper.slept(), vec![READ_DELAY]);
    assert_eq!(harness.clipboard.reads(), 0);
}
