use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use gtk::prelude::*;
use opentranslate_core::{Core, CoreEvents};

use crate::bridge::AsyncBridge;
use crate::controller::TranslatorApp;
use crate::deps;
use crate::documents::{DocumentsWindow, GioFolderRevealer};
use crate::history::{CoreHistoryPort, HistoryWindow};
use crate::quick_translate::availability::availability_at_startup;
use crate::quick_translate::clipboard::{attach_clipboard_reader, default_clipboard};
use crate::quick_translate::{
    ChordShortcutEvents, QuickTranslateRuntime, attach_text_delivery, delivery_channel,
};
use crate::settings::SettingsWindow;

const APPLICATION_ID: &str = "com.opentranslate.desktop";

struct Session {
    core: Arc<Core>,
    bridge: Rc<AsyncBridge>,
    chord_events: Arc<ChordShortcutEvents>,
    quick_translate: RefCell<Option<Arc<QuickTranslateRuntime>>>,
    window: RefCell<Option<Rc<TranslatorApp>>>,
    settings: RefCell<Option<Rc<SettingsWindow>>>,
    history: RefCell<Option<Rc<HistoryWindow>>>,
    documents: RefCell<Option<Rc<DocumentsWindow>>>,
}

pub fn run() -> glib::ExitCode {
    let chord_events = Arc::new(ChordShortcutEvents::new());
    let events: Arc<dyn CoreEvents> = chord_events.clone();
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
        chord_events,
        quick_translate: RefCell::new(None),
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
    {
        let session = Rc::clone(&session);
        application.connect_shutdown(move |_| {
            let slot = session.quick_translate.borrow();
            if let Some(runtime) = slot.as_ref() {
                runtime.shutdown();
            }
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
    start_quick_translate_runtime(session);
    wire_quick_translate(session, &translator);
    apply_saved_quick_translate_shortcut(session);
    translator.boot();
    translator.window_present();
    translator.focus_input();
    *session.window.borrow_mut() = Some(translator);
}

fn start_quick_translate_runtime(session: &Rc<Session>) {
    let already_running = session.quick_translate.borrow().is_some();
    if already_running {
        return;
    }
    let runtime = Arc::new(QuickTranslateRuntime::new(
        Arc::clone(&session.core),
        session.bridge.runtime_handle(),
        availability_at_startup(),
    ));
    if let Err(message) = session.chord_events.attach(Arc::clone(&runtime)) {
        eprintln!("quick translate attach failed: {message}");
        return;
    }
    *session.quick_translate.borrow_mut() = Some(runtime);
}

fn wire_quick_translate(session: &Rc<Session>, translator: &Rc<TranslatorApp>) {
    let context = glib::MainContext::default();
    let (clipboard, clipboard_reads) = default_clipboard();
    session.core.set_clipboard(Arc::new(clipboard));
    attach_clipboard_reader(&context, clipboard_reads);
    let (events, texts) = delivery_channel();
    session.core.set_quick_translate_events(Arc::new(events));
    let app_for_delivery = Rc::clone(translator);
    attach_text_delivery(&context, texts, move |text: String| {
        app_for_delivery.window_present();
        app_for_delivery.widgets.input.view.buffer().set_text(&text);
        app_for_delivery.focus_input();
    });
}

fn apply_saved_quick_translate_shortcut(session: &Rc<Session>) {
    let Some(runtime) = session.quick_translate.borrow().clone() else {
        return;
    };
    let core = Arc::clone(&session.core);
    session.bridge.submit(
        async move { core.settings_get() },
        move |outcome| match outcome {
            Ok(snapshot) => {
                let shortcuts = &snapshot.app.shortcuts;
                runtime.apply(
                    shortcuts.quick_translate.as_str(),
                    shortcuts.quick_translate_enabled,
                );
            }
            Err(error) => {
                eprintln!(
                    "quick translate settings load failed: {}",
                    error.category_id()
                );
            }
        },
    );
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
    let unavailable_note = session
        .quick_translate
        .borrow()
        .as_ref()
        .and_then(|runtime| runtime.unavailable_note());
    let created = SettingsWindow::new(
        Arc::clone(&session.core),
        Rc::clone(&session.bridge),
        Rc::clone(translator),
        unavailable_note,
    );
    created.wire_signals();
    *session.settings.borrow_mut() = Some(Rc::clone(&created));
    created
}
