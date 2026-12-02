use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::time::Duration;

use glib::timeout_add_local_once;
use gtk::prelude::*;
use opentranslate_core::Core;

use super::build::build_documents_window;
use super::flow::{DocumentsHost, DocumentsSession};
use super::port::{CoreDocumentsPort, DocumentsPort};
use super::render::render_all;
use super::reveal::FolderRevealer;
use super::state::{DocumentsState, file_patterns, pick_filters, translate_request};
use super::widgets::DocumentsWidgets;
use super::wiring::wire_documents;
use crate::actions::copy_to_clipboard;
use crate::bridge::AsyncBridge;
use crate::controller::TranslatorApp;
use crate::model::notice::failure_toast;

const COPIED_DURATION: Duration = Duration::from_millis(2000);

pub(super) fn attach_pick_filters(native: &gtk::FileChooserNative, formats: &[String]) {
    for filter in pick_filters(formats) {
        let gtk_filter = gtk::FileFilter::new();
        if filter.suffixes.is_empty() {
            gtk_filter.add_pattern("*");
        }
        for pattern in file_patterns(&filter.suffixes) {
            gtk_filter.add_pattern(&pattern);
        }
        gtk_filter.set_name(Some(&filter.name));
        native.add_filter(&gtk_filter);
    }
}

struct ControllerHost {
    window: Weak<DocumentsWindow>,
}

impl ControllerHost {
    fn with_window(&self, action: impl FnOnce(&DocumentsWindow)) {
        if let Some(window) = self.window.upgrade() {
            action(&window);
        }
    }
}

impl DocumentsHost for ControllerHost {
    fn render(&self) {
        self.with_window(DocumentsWindow::render);
    }

    fn toast_failure(&self, description: &str) {
        self.with_window(|window| {
            window.widgets.toasts.add_toast(failure_toast(description));
        });
    }
}

pub struct DocumentsWindow {
    pub(crate) widgets: DocumentsWidgets,
    pub(crate) session: Rc<DocumentsSession>,
    pub(super) main: Rc<TranslatorApp>,
    pub(super) syncing: Rc<Cell<bool>>,
    picking_native: Rc<RefCell<Option<gtk::FileChooserNative>>>,
    open_settings: Rc<dyn Fn()>,
    weak: Weak<DocumentsWindow>,
}

impl DocumentsWindow {
    #[must_use]
    pub fn new(
        core: Arc<Core>,
        bridge: Rc<AsyncBridge>,
        application: &libadwaita::Application,
        main: Rc<TranslatorApp>,
        revealer: Rc<dyn FolderRevealer>,
        open_settings: Rc<dyn Fn()>,
    ) -> Rc<Self> {
        let port: Rc<dyn DocumentsPort> = Rc::new(CoreDocumentsPort::new(core, bridge));
        let widgets = build_documents_window(application);
        Rc::new_cyclic(|weak| {
            let host: Rc<dyn DocumentsHost> = Rc::new(ControllerHost {
                window: weak.clone(),
            });
            let state = Rc::new(RefCell::new(DocumentsState::initial()));
            let session = DocumentsSession::new(port, revealer, state, host);
            let weak_for_listen = weak.clone();
            main.subscribe_session(move || {
                if let Some(window) = weak_for_listen.upgrade() {
                    window.render();
                }
            });
            Self {
                widgets,
                session,
                main,
                syncing: Rc::new(Cell::new(false)),
                picking_native: Rc::new(RefCell::new(None)),
                open_settings,
                weak: weak.clone(),
            }
        })
    }

    pub fn show_window(self: &Rc<Self>) {
        self.widgets.window.present();
        self.session.check_support();
    }

    pub fn wire_signals(self: &Rc<Self>) {
        wire_documents(self);
        self.render();
    }

    pub(crate) fn render(&self) {
        let session = self.main.state.borrow().clone();
        let docs = self.session.state.borrow().clone();
        self.syncing.set(true);
        render_all(&self.widgets, &session, &docs);
        self.syncing.set(false);
    }

    pub(super) fn hide_window(&self) {
        self.widgets.window.set_visible(false);
        self.main.boot();
    }

    pub(super) fn open_file_picker(&self) {
        let formats = self.session.state.borrow().formats();
        let native = gtk::FileChooserNative::new(
            None,
            Some(&self.widgets.window),
            gtk::FileChooserAction::Open,
            None,
            None,
        );
        native.set_modal(true);
        attach_pick_filters(&native, &formats);
        let session = Rc::clone(&self.session);
        let holder = Rc::clone(&self.picking_native);
        native.connect_response(move |dialog, response| {
            let picked = match response {
                gtk::ResponseType::Accept => dialog
                    .file()
                    .and_then(|file| file.path())
                    .map(|path| path.to_string_lossy().into_owned()),
                _ => None,
            };
            *holder.borrow_mut() = None;
            if let Some(path) = picked {
                session.pick(path);
            }
            dialog.destroy();
        });
        *self.picking_native.borrow_mut() = Some(native.clone());
        native.show();
    }

    pub(super) fn start_translate(&self) {
        let file = self
            .session
            .state
            .borrow()
            .selection
            .clone()
            .map(|picked| picked.file_path);
        let Some(file) = file else {
            return;
        };
        let (source, target) = {
            let state = self.main.state.borrow();
            (state.pair.source.clone(), state.pair.target.clone())
        };
        let Some(target) = target else {
            return;
        };
        let request = translate_request(&file, &source, &target);
        self.session.translate(request);
    }

    pub(super) fn copy_path(self: &Rc<Self>) {
        let Some(path) = self.session.state.borrow().output_path.clone() else {
            return;
        };
        copy_to_clipboard(&path);
        self.session.state.borrow_mut().copied_path = true;
        self.render();
        let session = Rc::clone(&self.session);
        let window = self.weak.clone();
        timeout_add_local_once(COPIED_DURATION, move || {
            session.state.borrow_mut().copied_path = false;
            if let Some(window) = window.upgrade() {
                window.render();
            }
        });
    }

    pub(super) fn copy_detail(self: &Rc<Self>) {
        let Some(detail) = self
            .session
            .state
            .borrow()
            .error
            .as_ref()
            .map(|error| error.detail.clone())
        else {
            return;
        };
        copy_to_clipboard(&detail);
        self.session.state.borrow_mut().copied_detail = true;
        self.render();
        let session = Rc::clone(&self.session);
        let window = self.weak.clone();
        timeout_add_local_once(COPIED_DURATION, move || {
            session.state.borrow_mut().copied_detail = false;
            if let Some(window) = window.upgrade() {
                window.render();
            }
        });
    }

    pub(super) fn dismiss_error(self: &Rc<Self>) {
        self.session.clear_error();
        self.render();
    }

    pub(super) fn toggle_details(self: &Rc<Self>) {
        let mut state = self.session.state.borrow_mut();
        state.details_open = !state.details_open;
        drop(state);
        self.render();
    }

    pub(super) fn open_settings(&self) {
        (self.open_settings)();
    }
}
