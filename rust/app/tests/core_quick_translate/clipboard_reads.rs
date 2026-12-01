use std::time::Duration;

use super::support::{keydown, press_at, qt_harness, qt_harness_without_clipboard};
use crate::core_support::START_MS;

const READ_DELAY: Duration = Duration::from_millis(100);

#[tokio::test]
async fn whitespace_only_clipboard_emits_nothing() {
    let harness = qt_harness(&["   \t\n "]);
    harness
        .core
        .set_shortcut("Ctrl+C+C".to_owned(), true)
        .unwrap();
    keydown(&harness, press_at(&harness.clock, "C", START_MS)).await;
    keydown(&harness, press_at(&harness.clock, "C", START_MS + 100)).await;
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
    keydown(&harness, press_at(&harness.clock, "C", START_MS)).await;
    keydown(&harness, press_at(&harness.clock, "C", START_MS + 100)).await;
    harness.core.quick_translate_now();
    assert_eq!(harness.events.texts(), Vec::<String>::new());
    assert_eq!(harness.sleeper.slept(), vec![READ_DELAY]);
    assert_eq!(harness.clipboard.reads(), 0);
}
