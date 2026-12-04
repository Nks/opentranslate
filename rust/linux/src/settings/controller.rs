use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::sync::Arc;

use gtk::prelude::*;
use libadwaita::Toast;
use libadwaita::prelude::*;
use opentranslate_core::Core;
use opentranslate_core::types::settings::SettingsSnapshot;

use super::SavedChange;
use super::build::build_settings_window;
use super::copy;
use super::flow::SettingsSession;
use super::pages_wiring;
use super::ports::{CorePort, SettingsHost, SettingsPort};
use super::recorder::RecorderModel;
use super::render::render_all;
use super::reset::ResetFlow;
use super::state::SettingsState;
use super::view;
use super::widgets::SettingsWidgets;
use super::wiring;
use super::{advanced, shortcuts};
use crate::bridge::AsyncBridge;
use crate::controller::TranslatorApp;
use crate::model::notice::failure_toast;

const SAVED_TOAST_TIMEOUT_SECONDS: u32 = 2;

struct ControllerHost {
    window: Weak<SettingsWindow>,
}

impl ControllerHost {
    fn with_window(&self, action: impl FnOnce(&SettingsWindow)) {
        if let Some(window) = self.window.upgrade() {
            action(&window);
        }
    }
}

impl SettingsHost for ControllerHost {
    fn render(&self) {
        self.with_window(SettingsWindow::render);
    }

    fn toast_saved(&self) {
        self.with_window(|window| {
            let toast = Toast::new(copy::SAVED);
            toast.set_timeout(SAVED_TOAST_TIMEOUT_SECONDS);
            window.widgets.window.add_toast(toast);
        });
    }

    fn toast(&self, text: &str) {
        self.with_window(|window| {
            window.widgets.window.add_toast(Toast::new(text));
        });
    }

    fn toast_failure(&self, description: &str) {
        self.with_window(|window| {
            window.widgets.window.add_toast(failure_toast(description));
        });
    }

    fn settings_saved(&self, change: &SavedChange, snapshot: &SettingsSnapshot) {
        self.with_window(|window| window.main.settings_saved(change, snapshot));
    }

    fn secret_saved(&self, provider_id: &str) {
        self.with_window(|window| window.main.secret_saved(provider_id));
    }
}

pub struct SettingsWindow {
    pub(crate) widgets: SettingsWidgets,
    pub(crate) session: Rc<SettingsSession>,
    main: Rc<TranslatorApp>,
    pub(super) syncing: Rc<Cell<bool>>,
    pub(super) picking_native: Rc<RefCell<Option<gtk::FileChooserNative>>>,
    pub(super) self_weak: Weak<SettingsWindow>,
    pub(super) recorder: RefCell<RecorderModel>,
    pub(super) recorder_controller: RefCell<Option<gtk::EventControllerKey>>,
    pub(super) reset_dialog: RefCell<Option<gtk::MessageDialog>>,
    pub(super) reset_flow: RefCell<ResetFlow>,
    pub(super) chord_unavailable: Option<String>,
    tray: Arc<crate::tray::TrayState>,
    quit_action: Option<gtk::gio::SimpleAction>,
    close_action: RefCell<Option<gtk::gio::SimpleAction>>,
}

impl SettingsWindow {
    #[must_use]
    pub fn new(
        core: Arc<Core>,
        bridge: Rc<AsyncBridge>,
        main: Rc<TranslatorApp>,
        chord_unavailable: Option<String>,
        tray: Arc<crate::tray::TrayState>,
        quit_action: Option<gtk::gio::SimpleAction>,
    ) -> Rc<Self> {
        let port: Rc<dyn SettingsPort> = Rc::new(CorePort::new(core, bridge));
        let descriptors = port.providers_list();
        let recorder = RecorderModel::new(
            copy::PLATFORM_LINUX,
            &SettingsState::initial().app.shortcuts.quick_translate,
        );
        let widgets = build_settings_window(&main.widgets.window, &descriptors, &recorder);
        let mut state = SettingsState::initial();
        state.descriptors = descriptors;
        Rc::new_cyclic(|weak| Self {
            widgets,
            session: SettingsSession::new(
                port,
                Rc::new(RefCell::new(state)),
                Rc::new(ControllerHost {
                    window: weak.clone(),
                }) as Rc<dyn SettingsHost>,
            ),
            main,
            syncing: Rc::new(Cell::new(false)),
            picking_native: Rc::new(RefCell::new(None)),
            self_weak: weak.clone(),
            recorder: RefCell::new(recorder),
            recorder_controller: RefCell::new(None),
            reset_dialog: RefCell::new(None),
            reset_flow: RefCell::new(ResetFlow::default()),
            chord_unavailable,
            tray,
            quit_action,
            close_action: RefCell::new(None),
        })
    }

    pub fn show(self: &Rc<Self>) {
        self.widgets.window.present();
        if !self.session.state.borrow().loaded {
            self.session.load();
            self.render();
        }
    }

    pub fn wire_signals(self: &Rc<Self>) {
        let window = Rc::clone(self);
        self.widgets.window.connect_close_request(move |_| {
            window.hide_window();
            glib::Propagation::Stop
        });
        wiring::wire_general(self);
        wiring::wire_providers(self);
        pages_wiring::wire_shortcuts(self);
        pages_wiring::wire_advanced(self);
        let close_action =
            crate::shortcuts::install_settings_window_shortcuts(&self.widgets.window);
        *self.close_action.borrow_mut() = Some(close_action);
        self.attach_tray_watcher();
    }

    fn attach_tray_watcher(self: &Rc<Self>) {
        let mut changes = self.tray.watch();
        let weak = Rc::downgrade(self);
        glib::MainContext::default().spawn_local(async move {
            while changes.changed().await.is_ok() {
                if let Some(window) = weak.upgrade() {
                    window.render();
                }
            }
        });
    }

    pub(super) fn render(&self) {
        let accelerators = self
            .session
            .state
            .borrow()
            .app
            .shortcuts
            .quick_translate
            .clone();
        self.recorder.borrow_mut().set_accelerator(&accelerators);
        let tray_note_active = self.tray.host_note_active();
        let (general, providers, shortcuts_snapshot, advanced_snapshot) = {
            let state = self.session.state.borrow();
            let recorder = self.recorder.borrow();
            (
                view::general_snapshot(&state, tray_note_active),
                view::providers_snapshot(&state),
                shortcuts::shortcuts_snapshot(&state, &recorder, self.chord_unavailable.as_deref()),
                advanced::advanced_snapshot(&state),
            )
        };
        self.syncing.set(true);
        render_all(
            &self.widgets,
            &general,
            &providers,
            &shortcuts_snapshot,
            &advanced_snapshot,
        );
        self.syncing.set(false);
        self.sync_recorder_controller();
    }

    fn sync_recorder_controller(&self) {
        let recording = self.recorder.borrow().is_recording();
        pages_wiring::set_recording_enabled(
            recording,
            self.quit_action.as_ref(),
            self.close_action.borrow().as_ref(),
        );
        let existing = self.recorder_controller.borrow_mut().take();
        match (existing, recording) {
            (None, true) => {
                if let Some(window) = self.self_weak.upgrade() {
                    let controller = pages_wiring::build_key_controller(&window);
                    self.widgets.window.add_controller(controller.clone());
                    *self.recorder_controller.borrow_mut() = Some(controller);
                }
            }
            (Some(controller), false) => {
                self.widgets.window.remove_controller(&controller);
            }
            (Some(controller), true) => {
                *self.recorder_controller.borrow_mut() = Some(controller);
            }
            (None, false) => {}
        }
    }

    fn hide_window(self: &Rc<Self>) {
        self.session.state.borrow_mut().set_stale();
        self.recorder.borrow_mut().cancel();
        self.widgets.window.set_visible(false);
        self.render();
    }
}
