use std::time::Duration;

use super::support::{keydown, press_at, qt_harness};
use crate::core_support::START_MS;

const READ_DELAY: Duration = Duration::from_millis(100);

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
    keydown(&harness, press_at(&harness.clock, "C", START_MS)).await;
    keydown(&harness, press_at(&harness.clock, "C", START_MS + 10)).await;
    assert_eq!(harness.events.texts(), Vec::<String>::new());
    assert_eq!(harness.sleeper.slept(), Vec::<Duration>::new());
    assert_eq!(harness.clipboard.reads(), 0);
}

#[tokio::test]
async fn never_registered_shortcut_ignores_every_key() {
    let harness = qt_harness(&["Hola"]);
    keydown(&harness, press_at(&harness.clock, "C", START_MS)).await;
    keydown(&harness, press_at(&harness.clock, "C", START_MS + 10)).await;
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
    keydown(&harness, press_at(&harness.clock, "C", START_MS)).await;
    keydown(&harness, press_at(&harness.clock, "C", START_MS + 100)).await;
    assert_eq!(harness.events.texts(), vec!["Hola".to_owned()]);
}

#[tokio::test]
async fn rejected_set_shortcut_leaves_a_disabled_state_disabled() {
    let harness = qt_harness(&["Hola"]);
    harness
        .core
        .set_shortcut("Ctrl+C+C".to_owned(), false)
        .unwrap();
    let reason = harness
        .core
        .set_shortcut("Alt+Shift+T".to_owned(), true)
        .err()
        .unwrap_or_default();
    assert_eq!(
        reason,
        "Primary modifier \"alt\" is not supported for the global quick-translate shortcut"
    );
    keydown(&harness, press_at(&harness.clock, "C", START_MS)).await;
    keydown(&harness, press_at(&harness.clock, "C", START_MS + 100)).await;
    assert_eq!(harness.events.texts(), Vec::<String>::new());
    assert_eq!(harness.sleeper.slept(), Vec::<Duration>::new());
    assert_eq!(harness.clipboard.reads(), 0);
}

#[tokio::test]
async fn ctrl_plus_q_is_accepted_though_the_app_hook_rejects_it() {
    let harness = qt_harness(&["Hola"]);
    harness
        .core
        .set_shortcut("Ctrl+Q".to_owned(), true)
        .unwrap();
    keydown(&harness, press_at(&harness.clock, "Q", START_MS)).await;
    assert_eq!(harness.events.texts(), vec!["Hola".to_owned()]);
    assert_eq!(harness.sleeper.slept(), vec![READ_DELAY]);
    assert_eq!(harness.clipboard.reads(), 1);
}
