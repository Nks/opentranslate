use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::runtime::Handle;
use tokio::sync::mpsc::UnboundedSender;

use super::TrayAction;
use super::service::TrayService;
use super::smoke_dbus::{
    SmokeLog, first_item_name, start_watcher, wait_for, wait_for_true, wait_names_gone,
};
use super::state::TrayState;

const SMOKE_ENV: &str = "OPENTRANSLATE_SMOKE_DISPLAY";
const DBUS_ENV: &str = "DBUS_SESSION_BUS_ADDRESS";
const SLOW_REGISTER: Duration = Duration::from_millis(400);

#[test]
fn a_late_spawn_after_show_tray_off_leaves_no_item_on_the_bus() {
    if std::env::var(SMOKE_ENV).is_err() || std::env::var(DBUS_ENV).is_err() {
        return;
    }
    let log = Arc::new(SmokeLog::default());
    match tokio::runtime::Runtime::new() {
        Ok(runtime) => runtime.block_on(run_late_spawn(Arc::clone(&log))),
        Err(error) => log.check(false, &format!("late spawn smoke runtime: {error}")),
    }
    let problems = log.problems();
    assert!(
        problems.is_empty(),
        "late spawn smoke problems: {problems:?}"
    );
}

#[test]
fn the_tray_stays_inactive_and_notes_without_a_watcher() {
    if std::env::var(SMOKE_ENV).is_err() || std::env::var(DBUS_ENV).is_err() {
        return;
    }
    let log = Arc::new(SmokeLog::default());
    match tokio::runtime::Runtime::new() {
        Ok(runtime) => runtime.block_on(run_without_watcher(Arc::clone(&log))),
        Err(error) => log.check(false, &format!("no watcher smoke runtime: {error}")),
    }
    let problems = log.problems();
    assert!(
        problems.is_empty(),
        "no watcher smoke problems: {problems:?}"
    );
}

async fn run_late_spawn(log: Arc<SmokeLog>) {
    let items = Arc::new(Mutex::new(Vec::new()));
    let watcher_conn = match start_watcher(&items, SLOW_REGISTER).await {
        Ok(connection) => connection,
        Err(reason) => {
            log.check(false, &reason);
            return;
        }
    };
    let state = Arc::new(TrayState::new());
    let (actions_sender, _actions) = tokio::sync::mpsc::unbounded_channel::<TrayAction>();
    let service = new_service(Arc::clone(&state), actions_sender);
    service.set_show_tray(true);
    service.set_show_tray(false);
    let late_name = wait_for(|| first_item_name(&items)).await;
    let Some(name) = late_name else {
        log.check(
            false,
            "the slow register still reaches the watcher stand-in",
        );
        service.teardown();
        return;
    };
    log.check(
        wait_names_gone(&watcher_conn, &name).await,
        "a spawn that finishes after showTray went off shuts its item down",
    );
    log.check(
        !state.is_active(),
        "the late spawn leaves the tray inactive with showTray off",
    );
    drop(watcher_conn.close().await);
    service.teardown();
}

async fn run_without_watcher(log: Arc<SmokeLog>) {
    let state = Arc::new(TrayState::new());
    let (actions_sender, _actions) = tokio::sync::mpsc::unbounded_channel::<TrayAction>();
    let service = new_service(Arc::clone(&state), actions_sender);
    service.set_show_tray(true);
    log.check(
        wait_for_true(|| state.offline_events() > 0).await,
        "a spawn without a watcher records the watcher going offline",
    );
    log.check(!state.is_active(), "no watcher leaves the tray inactive");
    log.check(
        state.host_note_active(),
        "the notes-group note lights up without a watcher",
    );
    service.teardown();
}

fn new_service(state: Arc<TrayState>, actions: UnboundedSender<TrayAction>) -> Arc<TrayService> {
    TrayService::new(state, Handle::current(), actions)
}
