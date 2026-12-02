use std::sync::Arc;
use std::sync::Mutex;
use std::sync::MutexGuard;
use std::sync::PoisonError;
use std::sync::atomic::{AtomicU64, Ordering};

use ksni::menu::{MenuItem, StandardItem};
use ksni::{Icon, OfflineReason, ToolTip, Tray, TrayMethods};
use tokio::runtime::Handle;
use tokio::sync::mpsc::UnboundedSender;

use super::icon::tray_pixmap;
use super::state::TrayState;
use super::{
    MENU_OPEN_LABEL, MENU_QUICK_TRANSLATE_LABEL, MENU_QUIT_LABEL, TRAY_TOOLTIP, TrayAction,
};

const TRAY_ID: &str = "opentranslate-desktop";

pub struct TrayService {
    state: Arc<TrayState>,
    runtime: Handle,
    actions: UnboundedSender<TrayAction>,
    generation: AtomicU64,
    handle: Mutex<Option<ksni::Handle<CoreTray>>>,
}

struct CoreTray {
    state: Arc<TrayState>,
    actions: UnboundedSender<TrayAction>,
}

impl Tray for CoreTray {
    fn id(&self) -> String {
        TRAY_ID.to_owned()
    }

    fn title(&self) -> String {
        TRAY_TOOLTIP.to_owned()
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        let _ignored = self.actions.send(TrayAction::Open);
    }

    fn secondary_activate(&mut self, _x: i32, _y: i32) {
        let _ignored = self.actions.send(TrayAction::Open);
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        tray_pixmap()
    }

    fn tool_tip(&self) -> ToolTip {
        ToolTip {
            title: TRAY_TOOLTIP.to_owned(),
            ..Default::default()
        }
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        vec![
            standard_item(MENU_OPEN_LABEL, &self.actions, TrayAction::Open),
            standard_item(
                MENU_QUICK_TRANSLATE_LABEL,
                &self.actions,
                TrayAction::QuickTranslate,
            ),
            MenuItem::Separator,
            standard_item(MENU_QUIT_LABEL, &self.actions, TrayAction::Quit),
        ]
    }

    fn watcher_online(&self) {
        self.state.set_registered(true);
    }

    fn watcher_offline(&self, reason: OfflineReason) -> bool {
        let _ignored = reason;
        self.state.record_offline();
        true
    }
}

fn standard_item(
    label: &str,
    actions: &UnboundedSender<TrayAction>,
    action: TrayAction,
) -> MenuItem<CoreTray> {
    let sender = actions.clone();
    StandardItem {
        label: label.to_owned(),
        activate: Box::new(move |_tray: &mut CoreTray| {
            let _ignored = sender.send(action);
        }),
        ..Default::default()
    }
    .into()
}

impl TrayService {
    #[must_use]
    pub fn new(
        state: Arc<TrayState>,
        runtime: Handle,
        actions: UnboundedSender<TrayAction>,
    ) -> Arc<Self> {
        Arc::new(Self {
            state,
            runtime,
            actions,
            generation: AtomicU64::new(0),
            handle: Mutex::new(None),
        })
    }

    pub fn set_show_tray(self: &Arc<Self>, show: bool) {
        if show && self.state.show_tray() && self.lock_handle().is_some() {
            return;
        }
        self.state.set_show_tray(show);
        self.teardown_handle();
        if !show {
            return;
        }
        let generation = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let service = Arc::clone(self);
        self.runtime.spawn(async move {
            service.spawn_item(generation).await;
        });
    }

    pub fn teardown(&self) {
        self.state.set_show_tray(false);
        self.teardown_handle();
    }

    fn teardown_handle(&self) {
        let mut slot = self.lock_handle();
        if let Some(handle) = slot.take() {
            handle.shutdown();
        }
        self.generation.fetch_add(1, Ordering::SeqCst);
        self.state.set_registered(false);
    }

    #[cfg(test)]
    #[must_use]
    pub(crate) fn current_generation(&self) -> u64 {
        self.generation.load(Ordering::SeqCst)
    }

    async fn spawn_item(self: Arc<Self>, generation: u64) {
        let tray = CoreTray {
            state: Arc::clone(&self.state),
            actions: self.actions.clone(),
        };
        let offline_before = self.state.offline_events();
        match tray.assume_sni_available(true).spawn().await {
            Ok(handle) => {
                let mut slot = self.lock_handle();
                if self.generation.load(Ordering::SeqCst) != generation {
                    handle.shutdown();
                    return;
                }
                *slot = Some(handle);
                if self.state.offline_events() == offline_before {
                    self.state.set_registered(true);
                }
            }
            Err(error) => {
                eprintln!("tray unavailable: {error}");
                self.state.set_registered(false);
            }
        }
    }

    fn lock_handle(&self) -> MutexGuard<'_, Option<ksni::Handle<CoreTray>>> {
        self.handle.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
