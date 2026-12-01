use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use gtk::prelude::*;
use opentranslate_core::{Core, CoreEvents, NoopCoreEvents};

use crate::bridge::AsyncBridge;
use crate::controller::TranslatorApp;
use crate::deps;
use crate::settings::SettingsWindow;

const APPLICATION_ID: &str = "com.opentranslate.desktop";

struct Session {
    core: Arc<Core>,
    bridge: Rc<AsyncBridge>,
    window: RefCell<Option<Rc<TranslatorApp>>>,
    settings: RefCell<Option<Rc<SettingsWindow>>>,
}

pub fn run() -> glib::ExitCode {
    let events: Arc<dyn CoreEvents> = Arc::new(NoopCoreEvents);
    let data_dir = deps::data_dir();
    let core = match deps::build_core(&data_dir, events) {
        Ok(core) => Arc::new(core),
        Err(error) => {
            eprintln!("core build failed: {}", error.category_id());
            return glib::ExitCode::FAILURE;
        }
    };
    let bridge = match AsyncBridge::new(&glib::MainContext::default()) {
        Ok(bridge) => Rc::new(bridge),
        Err(message) => {
            eprintln!("async bridge build failed: {message}");
            return glib::ExitCode::FAILURE;
        }
    };
    let session = Rc::new(Session {
        core,
        bridge,
        window: RefCell::new(None),
        settings: RefCell::new(None),
    });
    let application =
        libadwaita::Application::new(Some(APPLICATION_ID), gtk::gio::ApplicationFlags::empty());
    {
        let session = Rc::clone(&session);
        application.connect_activate(move |app| {
            on_activate(&session, app);
        });
    }
    application.run()
}

fn on_activate(session: &Rc<Session>, app: &libadwaita::Application) {
    let existing = session.window.borrow().clone();
    if let Some(translator) = existing {
        translator.window_present();
        return;
    }
    let translator = TranslatorApp::new(Arc::clone(&session.core), Rc::clone(&session.bridge), app);
    {
        let session_for_click = Rc::clone(session);
        let translator_for_click = Rc::clone(&translator);
        translator
            .widgets
            .empty
            .open_settings
            .connect_clicked(move |_| {
                let settings = settings_window(&session_for_click, &translator_for_click);
                settings.show();
            });
    }
    translator.boot();
    translator.window_present();
    translator.focus_input();
    *session.window.borrow_mut() = Some(translator);
}

fn settings_window(session: &Rc<Session>, translator: &Rc<TranslatorApp>) -> Rc<SettingsWindow> {
    let existing = session.settings.borrow().clone();
    if let Some(existing) = existing {
        return existing;
    }
    let created = SettingsWindow::new(
        Arc::clone(&session.core),
        Rc::clone(&session.bridge),
        Rc::clone(translator),
    );
    created.wire_signals();
    *session.settings.borrow_mut() = Some(Rc::clone(&created));
    created
}
