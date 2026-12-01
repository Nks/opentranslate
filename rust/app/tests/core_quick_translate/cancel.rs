use std::sync::Arc;
use std::task::Context;
use std::task::Poll;
use std::task::Waker;

use opentranslate_core::Clipboard;
use opentranslate_core::Core;
use opentranslate_core::QuickTranslateEvents;
use opentranslate_core::core::CoreDeps;
use opentranslate_core::deps::PathDataDir;
use opentranslate_core::secrets::SecretsVault;
use opentranslate_core::settings::SettingsPlatform;

use super::support::{GateSleeper, RecordingEvents, ScriptedClipboard, ctrl_press};
use crate::core_support::{FixedClock, START_MS, SeqIds, TempDir};

#[tokio::test]
async fn dropping_the_deferred_read_future_cancels_the_pending_read() {
    let dir = TempDir::new();
    let clock = Arc::new(FixedClock::new(START_MS));
    let events = Arc::new(RecordingEvents::default());
    let clipboard = Arc::new(ScriptedClipboard::new(&["Hola"]));
    let sleeper = Arc::new(GateSleeper::new());
    let core = Arc::new(
        Core::new(CoreDeps {
            clock: clock.clone(),
            ids: Arc::new(SeqIds::default()),
            data_dir: Arc::new(PathDataDir::new(dir.path())),
            vault: SecretsVault::in_memory(dir.path(), clock.clone(), None),
            platform: SettingsPlatform::Linux,
            events: events.clone(),
            sleeper: sleeper.clone(),
        })
        .expect("core builds"),
    );
    core.set_clipboard(clipboard.clone() as Arc<dyn Clipboard>);
    core.set_quick_translate_events(events.clone() as Arc<dyn QuickTranslateEvents>);
    core.set_shortcut("Ctrl+C+C".to_owned(), true)
        .expect("accepted");

    clock.set(START_MS);
    assert!(
        !core.chord_key_down(&ctrl_press("C")),
        "the first press only records the tap"
    );
    clock.set(START_MS + 100);
    assert!(
        core.chord_key_down(&ctrl_press("C")),
        "the second press completes the chord"
    );

    let held = sleeper.hold().await;
    let mut read = Box::pin(core.chord_clipboard_read());
    let mut context = Context::from_waker(Waker::noop());
    assert!(
        matches!(read.as_mut().poll(&mut context), Poll::Pending),
        "the deferred read should be waiting on the gated delay"
    );
    drop(read);
    drop(held);
    for _ in 0..10 {
        tokio::task::yield_now().await;
    }
    assert_eq!(
        clipboard.reads(),
        0,
        "the dropped read must never reach the clipboard"
    );
    assert_eq!(events.texts(), Vec::<String>::new());
}
