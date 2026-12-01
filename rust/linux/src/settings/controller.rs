use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::sync::Arc;

use gtk::prelude::*;
use libadwaita::Toast;
use libadwaita::prelude::*;
use opentranslate_core::Core;

use super::build::build_settings_window;
use super::copy;
use super::flow::SettingsSession;
use super::ports::{CorePort, SettingsHost, SettingsPort};
use super::render::render_all;
use super::state::SettingsState;
use super::view;
use super::widgets::SettingsWidgets;
use super::wiring;
use crate::bridge::AsyncBridge;
use crate::controller::TranslatorApp;
use crate::model::notice::failure_toast;

const SAVED_TOAST_TIMEOUT_MS: u32 = 2000;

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
            toast.set_timeout(SAVED_TOAST_TIMEOUT_MS);
            window.widgets.window.add_toast(toast);
        });
    }

    fn toast_failure(&self, description: &str) {
        self.with_window(|window| {
            window.widgets.window.add_toast(failure_toast(description));
        });
    }

    fn reload_main_window(&self) {
        self.with_window(|window| window.main.boot());
    }
}

pub struct SettingsWindow {
    pub(super) widgets: SettingsWidgets,
    pub(super) session: Rc<SettingsSession>,
    main: Rc<TranslatorApp>,
    pub(super) syncing: Rc<Cell<bool>>,
    pub(super) picking_native: Rc<RefCell<Option<gtk::FileChooserNative>>>,
}

impl SettingsWindow {
    #[must_use]
    pub fn new(core: Arc<Core>, bridge: Rc<AsyncBridge>, main: Rc<TranslatorApp>) -> Rc<Self> {
        let port: Rc<dyn SettingsPort> = Rc::new(CorePort::new(core, bridge));
        let descriptors = port.providers_list();
        let widgets = build_settings_window(&main.widgets.window, &descriptors);
        let mut state = SettingsState::initial();
        state.descriptors = descriptors;
        Rc::new_cyclic(|weak| {
            let host: Rc<dyn SettingsHost> = Rc::new(ControllerHost {
                window: weak.clone(),
            });
            let session = SettingsSession::new(port, Rc::new(RefCell::new(state)), host);
            Self {
                widgets,
                session,
                main,
                syncing: Rc::new(Cell::new(false)),
                picking_native: Rc::new(RefCell::new(None)),
            }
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
    }

    pub(super) fn render(&self) {
        let (general, providers) = {
            let state = self.session.state.borrow();
            (
                view::general_snapshot(&state),
                view::providers_snapshot(&state),
            )
        };
        self.syncing.set(true);
        render_all(&self.widgets, &general, &providers);
        self.syncing.set(false);
    }

    fn hide_window(self: &Rc<Self>) {
        self.session.state.borrow_mut().set_stale();
        self.widgets.window.set_visible(false);
        self.render();
    }
}
