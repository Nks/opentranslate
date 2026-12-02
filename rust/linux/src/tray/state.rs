use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use tokio::sync::watch;

pub struct TrayState {
    show_tray: AtomicBool,
    registered: AtomicBool,
    offline_events: AtomicU64,
    changes: watch::Sender<bool>,
}

impl Default for TrayState {
    fn default() -> Self {
        Self::new()
    }
}

impl TrayState {
    #[must_use]
    pub fn new() -> Self {
        Self {
            show_tray: AtomicBool::new(true),
            registered: AtomicBool::new(false),
            offline_events: AtomicU64::new(0),
            changes: watch::channel(false).0,
        }
    }

    pub fn set_show_tray(&self, show: bool) {
        self.show_tray.store(show, Ordering::SeqCst);
        self.publish();
    }

    pub fn set_registered(&self, registered: bool) {
        self.registered.store(registered, Ordering::SeqCst);
        self.publish();
    }

    pub fn record_offline(&self) {
        self.offline_events.fetch_add(1, Ordering::SeqCst);
        self.set_registered(false);
    }

    #[must_use]
    pub fn offline_events(&self) -> u64 {
        self.offline_events.load(Ordering::SeqCst)
    }

    #[must_use]
    pub fn show_tray(&self) -> bool {
        self.show_tray.load(Ordering::SeqCst)
    }

    #[must_use]
    pub fn is_active(&self) -> bool {
        self.show_tray.load(Ordering::SeqCst) && self.registered.load(Ordering::SeqCst)
    }

    #[must_use]
    pub fn host_note_active(&self) -> bool {
        self.show_tray.load(Ordering::SeqCst) && !self.registered.load(Ordering::SeqCst)
    }

    #[must_use]
    pub fn watch(&self) -> watch::Receiver<bool> {
        self.changes.subscribe()
    }

    fn publish(&self) {
        let _ignored = self.changes.send(self.is_active());
    }
}

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;
