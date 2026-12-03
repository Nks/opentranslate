use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use glib::MainContext;
use opentranslate_core::deps::{PathDataDir, TokioSleeper};
use opentranslate_core::settings::SettingsPlatform;
use opentranslate_core::types::settings::{AppSettingsPatch, SettingsPatch, Theme};
use opentranslate_core::{Core, CoreDeps, NoopCoreEvents, SecretsVault};

use super::ports::{CorePort, SettingsPort};
use crate::bridge::AsyncBridge;
use crate::deps::{SystemClock, UuidV4Source};

fn scratch_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    PathBuf::from(format!(
        "/tmp/translator-rn-gtkfind2-coreport-{name}-{}-{nanos}",
        std::process::id()
    ))
}

fn build_port(dir: &std::path::Path, context: &MainContext) -> (CorePort, Rc<AsyncBridge>) {
    let clock: Arc<dyn opentranslate_core::Clock> = Arc::new(SystemClock);
    let vault = SecretsVault::in_memory(dir, Arc::clone(&clock), None);
    let core = match Core::new(CoreDeps {
        clock,
        ids: Arc::new(UuidV4Source::default()),
        data_dir: Arc::new(PathDataDir::new(dir)),
        vault,
        platform: SettingsPlatform::Linux,
        events: Arc::new(NoopCoreEvents),
        sleeper: Arc::new(TokioSleeper),
    }) {
        Ok(core) => Arc::new(core),
        Err(error) => panic!("core: {}", error.category_id()),
    };
    let bridge = match AsyncBridge::new(context) {
        Ok(bridge) => Rc::new(bridge),
        Err(message) => panic!("bridge: {message}"),
    };
    (CorePort::new(core, Rc::clone(&bridge)), bridge)
}

fn pump_until(context: &MainContext, done: &Rc<std::cell::Cell<bool>>) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !done.get() && Instant::now() < deadline {
        let _ignored = context.iteration(true);
    }
}

#[test]
fn queued_settings_writes_always_complete() {
    let dir = scratch_dir("queued");
    std::fs::create_dir_all(&dir).unwrap_or_default();
    let context = MainContext::new();
    let (port, _bridge) = build_port(&dir, &context);
    let first_done = Rc::new(std::cell::Cell::new(false));
    let second_done = Rc::new(std::cell::Cell::new(false));
    let flag = Rc::clone(&first_done);
    port.settings_update(
        SettingsPatch {
            app: Some(AppSettingsPatch {
                theme: Some(Theme::Dark),
                ..AppSettingsPatch::default()
            }),
            ..SettingsPatch::default()
        },
        Box::new(move |outcome| {
            assert!(outcome.is_ok(), "first update should land");
            flag.set(true);
        }),
    );
    let flag = Rc::clone(&second_done);
    port.settings_reset(Box::new(move |outcome| {
        assert!(outcome.is_ok(), "reset should land after the update");
        flag.set(true);
    }));
    pump_until(&context, &first_done);
    pump_until(&context, &second_done);
    assert!(first_done.get(), "the queued update never completed");
    assert!(second_done.get(), "the queued reset never completed");
    let _ignored = std::fs::remove_dir_all(&dir);
}

#[test]
fn settings_reset_restores_defaults_and_get_reads_them() {
    let dir = scratch_dir("reset");
    std::fs::create_dir_all(&dir).unwrap_or_default();
    let context = MainContext::new();
    let (port, _bridge) = build_port(&dir, &context);
    let updated = Rc::new(std::cell::Cell::new(false));
    let flag = Rc::clone(&updated);
    port.settings_update(
        SettingsPatch {
            app: Some(AppSettingsPatch {
                theme: Some(Theme::Dark),
                ..AppSettingsPatch::default()
            }),
            ..SettingsPatch::default()
        },
        Box::new(move |_outcome| flag.set(true)),
    );
    pump_until(&context, &updated);
    let done = Rc::new(std::cell::Cell::new(false));
    let flag = Rc::clone(&done);
    port.settings_reset(Box::new(move |outcome| {
        assert!(outcome.is_ok(), "reset should succeed");
        flag.set(true);
    }));
    pump_until(&context, &done);
    assert!(done.get(), "reset never completed");
    let checked = Rc::new(std::cell::Cell::new(false));
    let flag = Rc::clone(&checked);
    let store: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
    let cell = Rc::clone(&store);
    port.settings_get(Box::new(move |outcome| {
        let theme = outcome.map_or(String::new(), |snapshot| {
            format!("{:?}", snapshot.app.theme)
        });
        *cell.borrow_mut() = Some(theme);
        flag.set(true);
    }));
    pump_until(&context, &checked);
    assert_eq!(store.borrow().as_deref(), Some("System"));
    let _ignored = std::fs::remove_dir_all(&dir);
}
