use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use gtk::prelude::*;
use opentranslate_core::{Core, CoreEvents, NoopCoreEvents};

use crate::bridge::AsyncBridge;
use crate::controller::TranslatorApp;
use crate::deps;
use crate::documents::{DocumentsWindow, GioFolderRevealer};
use crate::history::{CoreHistoryPort, HistoryWindow};
use crate::settings::SettingsWindow;

const APPLICATION_ID: &str = "com.opentranslate.desktop";

struct Session {
    core: Arc<Core>,
    bridge: Rc<AsyncBridge>,
    window: RefCell<Option<Rc<TranslatorApp>>>,
    settings: RefCell<Option<Rc<SettingsWindow>>>,
    history: RefCell<Option<Rc<HistoryWindow>>>,
    documents: RefCell<Option<Rc<DocumentsWindow>>>,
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
        history: RefCell::new(None),
        documents: RefCell::new(None),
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
    wire_nav_buttons(session, &translator, app);
    wire_main_shortcuts(session, &translator);
    translator.boot();
    translator.window_present();
    translator.focus_input();
    *session.window.borrow_mut() = Some(translator);
}

fn wire_nav_buttons(
    session: &Rc<Session>,
    translator: &Rc<TranslatorApp>,
    app: &libadwaita::Application,
) {
    {
        let session_for_click = Rc::clone(session);
        let translator_for_click = Rc::clone(translator);
        translator
            .widgets
            .header
            .settings
            .connect_clicked(move |_| {
                let settings = settings_window(&session_for_click, &translator_for_click);
                settings.show();
            });
    }
    {
        let session_for_click = Rc::clone(session);
        let translator_for_click = Rc::clone(translator);
        let app_for_click = app.clone();
        translator.widgets.header.history.connect_clicked(move |_| {
            let history = history_window(&session_for_click, &translator_for_click, &app_for_click);
            history.show_window();
        });
    }
    {
        let session_for_click = Rc::clone(session);
        let translator_for_click = Rc::clone(translator);
        let app_for_click = app.clone();
        translator
            .widgets
            .header
            .documents
            .connect_clicked(move |_| {
                let documents =
                    documents_window(&session_for_click, &translator_for_click, &app_for_click);
                documents.show_window();
            });
    }
}

fn wire_main_shortcuts(session: &Rc<Session>, translator: &Rc<TranslatorApp>) {
    let settings_session = Rc::clone(session);
    let settings_translator = Rc::clone(translator);
    crate::shortcuts::Shortcuts::default()
        .with_quit(crate::shortcuts::quit_handler(&translator.widgets.window))
        .with_settings(Rc::new(move || {
            let settings = settings_window(&settings_session, &settings_translator);
            settings.show();
        }))
        .install(&translator.widgets.window);
}

fn history_window(
    session: &Rc<Session>,
    translator: &Rc<TranslatorApp>,
    app: &libadwaita::Application,
) -> Rc<HistoryWindow> {
    let existing = session.history.borrow().clone();
    if let Some(existing) = existing {
        return existing;
    }
    let port: Rc<dyn crate::history::HistoryPort> = Rc::new(CoreHistoryPort::new(
        Arc::clone(&session.core),
        Rc::clone(&session.bridge),
    ));
    let reopen_target = Rc::clone(translator);
    let created = HistoryWindow::new(
        app,
        port,
        Rc::new(move |entry| {
            reopen_target.apply_reopen(&entry);
            reopen_target.window_present();
        }),
    );
    created.wire_signals();
    *session.history.borrow_mut() = Some(Rc::clone(&created));
    created
}

fn documents_window(
    session: &Rc<Session>,
    translator: &Rc<TranslatorApp>,
    app: &libadwaita::Application,
) -> Rc<DocumentsWindow> {
    let existing = session.documents.borrow().clone();
    if let Some(existing) = existing {
        return existing;
    }
    let open_settings_session = Rc::clone(session);
    let open_settings_translator = Rc::clone(translator);
    let created = DocumentsWindow::new(
        Arc::clone(&session.core),
        Rc::clone(&session.bridge),
        app,
        Rc::clone(translator),
        Rc::new(GioFolderRevealer),
        Rc::new(move || {
            let settings = settings_window(&open_settings_session, &open_settings_translator);
            settings.show();
        }),
    );
    created.wire_signals();
    *session.documents.borrow_mut() = Some(Rc::clone(&created));
    created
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
