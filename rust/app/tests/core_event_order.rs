mod core_support;

use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use core_support::{FixedClock, NoopSleeper, START_MS, SeqIds, TempDir};
use opentranslate_core::core::{Core, CoreDeps};
use opentranslate_core::deps::{CoreEvents, PathDataDir};
use opentranslate_core::secrets::SecretsVault;
use opentranslate_core::settings::SettingsPlatform;
use opentranslate_core::types::settings::{
    AppSettingsPatch, CloseBehavior, SettingsPatch, ShortcutsPatch,
};
use serde_json::Value;

const ROUNDS: usize = 40;
const WRITERS: usize = 2;
const EVENTS_PER_WRITE: usize = 3;
const SLOW_EVENT: Duration = Duration::from_millis(10);
const ACCELERATOR: &str = "CommandOrControl+C+C";
const OPEN_MAIN: &str = "CommandOrControl+Shift+T";
const CLOSE_BEHAVIORS: [CloseBehavior; 3] =
    [CloseBehavior::Ask, CloseBehavior::Hide, CloseBehavior::Quit];

#[derive(Default)]
struct SleepingEvents {
    seen: Mutex<Vec<String>>,
}

impl SleepingEvents {
    fn record(&self, event: String) {
        self.seen.lock().expect("events unlocked").push(event);
    }

    fn snapshot(&self) -> Vec<String> {
        self.seen.lock().expect("events unlocked").clone()
    }
}

impl CoreEvents for SleepingEvents {
    fn apply_shortcuts(&self, accelerator: String, enabled: bool) {
        if enabled {
            thread::sleep(SLOW_EVENT);
        }
        self.record(format!("shortcuts:{accelerator}|{enabled}"));
    }

    fn apply_tray(&self, show_tray: bool) {
        self.record(format!("tray:{show_tray}"));
    }

    fn apply_close_behavior(&self, behavior: String) {
        self.record(format!("close:{behavior}"));
    }
}

fn writer_patch(
    behavior: CloseBehavior,
    show_tray: bool,
    quick_translate_enabled: bool,
) -> SettingsPatch {
    SettingsPatch {
        app: Some(AppSettingsPatch {
            show_tray: Some(show_tray),
            close_behavior: Some(behavior),
            shortcuts: Some(ShortcutsPatch {
                quick_translate: Some(ACCELERATOR.to_owned()),
                open_main: Some(OPEN_MAIN.to_owned()),
                quick_translate_enabled: Some(quick_translate_enabled),
            }),
            ..AppSettingsPatch::default()
        }),
        ..SettingsPatch::default()
    }
}

fn last_event_with<'events>(seen: &'events [String], prefix: &str) -> &'events str {
    seen.iter()
        .rev()
        .find(|event| event.starts_with(prefix))
        .expect("event emitted")
        .as_str()
}

#[test]
fn concurrent_settings_writes_emit_events_in_disk_write_order() {
    let dir = TempDir::new();
    let clock = Arc::new(FixedClock::new(START_MS));
    let events = Arc::new(SleepingEvents::default());
    let core = Arc::new(
        Core::new(CoreDeps {
            clock: clock.clone(),
            ids: Arc::new(SeqIds::default()),
            data_dir: Arc::new(PathDataDir::new(dir.path())),
            vault: SecretsVault::in_memory(dir.path(), clock, None),
            platform: SettingsPlatform::Linux,
            events: events.clone(),
            sleeper: Arc::new(NoopSleeper),
        })
        .unwrap(),
    );
    for round in 0..ROUNDS {
        let left_core = Arc::clone(&core);
        let left_patch = writer_patch(CLOSE_BEHAVIORS[round % 3], true, true);
        let left = thread::spawn(move || left_core.settings_update(&left_patch));
        let right_core = Arc::clone(&core);
        let right_patch = writer_patch(CLOSE_BEHAVIORS[(round + 1) % 3], false, false);
        let right = thread::spawn(move || right_core.settings_update(&right_patch));
        left.join().expect("left thread").expect("left write");
        right.join().expect("right thread").expect("right write");

        let seen = events.snapshot();
        assert_eq!(
            seen.len(),
            (round + 1) * WRITERS * EVENTS_PER_WRITE,
            "every accepted write emitted its events"
        );
        let written: Value = serde_json::from_str(&dir.settings_text()).expect("settings file");
        assert_eq!(
            last_event_with(&seen, "shortcuts:"),
            format!(
                "shortcuts:{ACCELERATOR}|{}",
                written["app"]["shortcuts"]["quickTranslateEnabled"]
            ),
            "the last shortcuts event matches the file on disk"
        );
        assert_eq!(
            last_event_with(&seen, "tray:"),
            format!("tray:{}", written["app"]["showTray"]),
            "the last tray event matches the file on disk"
        );
        assert_eq!(
            last_event_with(&seen, "close:"),
            format!(
                "close:{}",
                written["app"]["closeBehavior"]
                    .as_str()
                    .expect("close behavior")
            ),
            "the last close event matches the file on disk"
        );
    }
}
