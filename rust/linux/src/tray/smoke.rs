use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use gtk::prelude::*;
use tokio::sync::mpsc::UnboundedReceiver;
use zbus::zvariant::{OwnedValue, Value};

use super::service::TrayService;
use super::smoke_dbus::{
    SmokeLog, first_item_name, menu_entries, start_watcher, wait_for, wait_for_true,
    wait_names_gone,
};
use super::state::TrayState;
use super::{
    MENU_OPEN_LABEL, MENU_QUICK_TRANSLATE_LABEL, MENU_QUIT_LABEL, TRAY_TOOLTIP, TrayAction,
};

const SMOKE_ENV: &str = "OPENTRANSLATE_SMOKE_DISPLAY";
const DBUS_ENV: &str = "DBUS_SESSION_BUS_ADDRESS";

#[test]
fn tray_smoke_registers_labels_and_follows_the_host() {
    if std::env::var(SMOKE_ENV).is_err() || std::env::var(DBUS_ENV).is_err() {
        return;
    }
    let log = Arc::new(SmokeLog::default());
    let application = libadwaita::Application::new(
        Some("com.opentranslate.desktop.smoke.translator.rn.gtktray"),
        gtk::gio::ApplicationFlags::NON_UNIQUE,
    );
    {
        let log = Arc::clone(&log);
        application.connect_activate(move |app| {
            let _ignored = libadwaita::init();
            match tokio::runtime::Runtime::new() {
                Ok(runtime) => runtime.block_on(run_steps(Arc::clone(&log))),
                Err(error) => log.check(false, &format!("tray smoke runtime: {error}")),
            }
            app.quit();
        });
    }
    let _ignored = application.run_with_args(&["translator-rn-gtktray-tray-smoke"]);
    let problems = log.problems();
    assert!(problems.is_empty(), "tray smoke problems: {problems:?}");
}

async fn run_steps(log: Arc<SmokeLog>) {
    let items = Arc::new(Mutex::new(Vec::new()));
    let watcher_conn = match start_watcher(&items, Duration::ZERO).await {
        Ok(connection) => connection,
        Err(reason) => {
            log.check(false, &reason);
            return;
        }
    };
    let state = Arc::new(TrayState::new());
    let (actions_sender, mut actions) = tokio::sync::mpsc::unbounded_channel::<TrayAction>();
    let service = TrayService::new(
        Arc::clone(&state),
        tokio::runtime::Handle::current(),
        actions_sender,
    );
    service.set_show_tray(true);
    let name = wait_for(|| first_item_name(&items)).await;
    let Some(name) = name else {
        log.check(false, "watcher recorded a StatusNotifierItem registration");
        return;
    };
    log.check(
        wait_for_true(|| state.is_active()).await,
        "host present makes the tray active",
    );
    log.check(
        !state.host_note_active(),
        "the notes-group note stays hidden while a host is present",
    );
    check_no_churn_on_a_no_change_save(&log, &service, &items, &state).await;
    check_tooltip(&log, &watcher_conn, &name).await;
    check_menu_labels(&log, &watcher_conn, &name).await;
    check_click_actions(&log, &watcher_conn, &name, &mut actions).await;
    service.set_show_tray(false);
    log.check(
        wait_names_gone(&watcher_conn, &name).await,
        "showTray off unregisters the item name",
    );
    log.check(
        wait_for_true(|| !state.is_active()).await,
        "showTray off leaves the tray inactive",
    );
    drop(watcher_conn.close().await);
    service.set_show_tray(true);
    tokio::time::sleep(Duration::from_millis(400)).await;
    log.check(!state.is_active(), "no host leaves the tray inactive");
    log.check(
        state.host_note_active(),
        "the notes-group note lights up without a host",
    );
    service.teardown();
}

async fn check_no_churn_on_a_no_change_save(
    log: &Arc<SmokeLog>,
    service: &Arc<TrayService>,
    items: &Arc<Mutex<Vec<String>>>,
    state: &Arc<TrayState>,
) {
    let generation_before = service.current_generation();
    service.set_show_tray(true);
    tokio::time::sleep(Duration::from_millis(400)).await;
    log.check(
        service.current_generation() == generation_before,
        "a no-change settings save leaves the tray generation untouched",
    );
    let sni_registrations: Vec<String> = items
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .filter(|item| item.starts_with("org.kde.StatusNotifierItem-"))
        .cloned()
        .collect();
    log.check(
        sni_registrations.len() == 1,
        "a no-change settings save registers no second item",
    );
    log.check(
        state.is_active(),
        "the tray is active after a no-change settings save",
    );
}

async fn check_tooltip(log: &Arc<SmokeLog>, conn: &zbus::Connection, name: &str) {
    let outcome = async {
        let proxy = zbus::Proxy::new(
            conn,
            name,
            "/StatusNotifierItem",
            "org.kde.StatusNotifierItem",
        )
        .await
        .map_err(|error| error.to_string())?;
        let tooltip = proxy
            .get_property::<OwnedValue>("ToolTip")
            .await
            .map_err(|error| error.to_string())?;
        Ok::<Value<'static>, String>(Value::from(tooltip))
    }
    .await;
    match outcome {
        Ok(Value::Structure(structure)) => {
            let title = structure
                .fields()
                .get(2)
                .map_or_else(String::new, |title| match title {
                    Value::Str(text) => text.to_string(),
                    _ => String::new(),
                });
            log.check(
                title == TRAY_TOOLTIP,
                &format!("ToolTip title carries today's tooltip, got {title:?}"),
            );
        }
        Ok(other) => log.check(false, &format!("ToolTip is not a structure: {other:?}")),
        Err(error) => log.check(false, &format!("ToolTip read failed: {error}")),
    }
}

async fn check_menu_labels(log: &Arc<SmokeLog>, conn: &zbus::Connection, name: &str) {
    let entries = match menu_entries(conn, name).await {
        Ok(entries) => entries,
        Err(error) => {
            log.check(false, &format!("menu layout read failed: {error}"));
            return;
        }
    };
    let labels: Vec<String> = entries
        .iter()
        .filter(|(_id, _label, item_type)| item_type != "separator")
        .map(|(_id, label, _item_type)| label.clone())
        .collect();
    log.check(
        labels
            == vec![
                MENU_OPEN_LABEL.to_owned(),
                MENU_QUICK_TRANSLATE_LABEL.to_owned(),
                MENU_QUIT_LABEL.to_owned(),
            ],
        &format!("menu labels match today's tray menu, got {labels:?}"),
    );
    log.check(
        entries
            .iter()
            .any(|(_id, _label, item_type)| item_type == "separator"),
        "the menu keeps the separator before Quit",
    );
}

async fn check_click_actions(
    log: &Arc<SmokeLog>,
    conn: &zbus::Connection,
    name: &str,
    actions: &mut UnboundedReceiver<TrayAction>,
) {
    let entries = match menu_entries(conn, name).await {
        Ok(entries) => entries,
        Err(error) => {
            log.check(false, &format!("menu layout for clicks failed: {error}"));
            return;
        }
    };
    let proxy = match zbus::Proxy::new(conn, name, "/MenuBar", "com.canonical.dbusmenu").await {
        Ok(proxy) => proxy,
        Err(error) => {
            log.check(false, &format!("menu proxy for clicks failed: {error}"));
            return;
        }
    };
    let expectations = [
        (MENU_OPEN_LABEL, TrayAction::Open),
        (MENU_QUICK_TRANSLATE_LABEL, TrayAction::QuickTranslate),
        (MENU_QUIT_LABEL, TrayAction::Quit),
    ];
    for (label, expected) in expectations {
        let Some((id, _label, _item_type)) = entries.iter().find(|entry| entry.1 == label) else {
            log.check(
                false,
                &format!("menu item {label} found for the click check"),
            );
            continue;
        };
        let Ok(data) = OwnedValue::try_from(Value::from(0i32)) else {
            log.check(false, "click timestamp encodes as a variant");
            continue;
        };
        let outcome = proxy
            .call_method("Event", &(*id, "clicked".to_string(), data, 0u32))
            .await;
        if outcome.is_err() {
            log.check(false, &format!("menu Event for {label} reached the item"));
            continue;
        }
        let received = receive_action(actions).await;
        log.check(
            received == Some(expected),
            &format!("clicking {label} delivers the matching tray action"),
        );
    }
}

async fn receive_action(actions: &mut UnboundedReceiver<TrayAction>) -> Option<TrayAction> {
    for _ in 0..80 {
        if let Ok(action) = actions.try_recv() {
            return Some(action);
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    None
}
