use std::cell::{OnceCell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use gtk::prelude::*;
use opentranslate_core::{Core, CoreEvents};
use tokio::sync::mpsc::UnboundedReceiver;

use crate::bridge::AsyncBridge;
use crate::close::{CloseCoordinator, GtkCloseActions};
use crate::controller::TranslatorApp;
use crate::deps;
use crate::documents::DocumentsWindow;
use crate::history::HistoryWindow;
use crate::quick_translate::availability::availability_at_startup;
use crate::quick_translate::clipboard::{attach_clipboard_reader, default_clipboard};
use crate::quick_translate::notices;
use crate::quick_translate::{
    ChordShortcutEvents, QuickTranslateRuntime, attach_text_delivery, delivery_channel,
};
use crate::settings::SettingsWindow;
use crate::tray::{TrayAction, TrayService, TrayState};

const APPLICATION_ID: &str = "com.opentranslate.desktop";

pub(crate) struct Session {
    pub(crate) core: Arc<Core>,
    pub(crate) bridge: Rc<AsyncBridge>,
    pub(crate) chord_events: Arc<ChordShortcutEvents>,
    pub(crate) tray_state: Arc<TrayState>,
    pub(crate) tray_service: OnceCell<Arc<TrayService>>,
    pub(crate) quitting: Arc<AtomicBool>,
    pub(crate) close: RefCell<Option<Rc<CloseCoordinator>>>,
    pub(crate) application: RefCell<Option<libadwaita::Application>>,
    pub(crate) window: RefCell<Option<Rc<TranslatorApp>>>,
    pub(crate) settings: RefCell<Option<Rc<SettingsWindow>>>,
    pub(crate) history: RefCell<Option<Rc<HistoryWindow>>>,
    pub(crate) documents: RefCell<Option<Rc<DocumentsWindow>>>,
    pub(crate) quick_translate: RefCell<Option<Arc<QuickTranslateRuntime>>>,
}

impl Session {
    fn tray_service(&self) -> Option<&Arc<TrayService>> {
        self.tray_service.get()
    }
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
    let tray_state = Arc::new(TrayState::new());
    let (actions_sender, actions_receiver) = tokio::sync::mpsc::unbounded_channel();
    let tray_service = TrayService::new(
        Arc::clone(&tray_state),
        bridge.runtime_handle(),
        actions_sender,
    );
    if let Err(message) = chord_events.attach_tray(Arc::clone(&tray_service)) {
        eprintln!("tray attach failed: {message}");
    }
    let session = Rc::new(Session {
        core,
        bridge,
        chord_events,
        tray_state,
        tray_service: OnceCell::from(tray_service),
        quitting: Arc::new(AtomicBool::new(false)),
        close: RefCell::new(None),
        application: RefCell::new(None),
        window: RefCell::new(None),
        settings: RefCell::new(None),
        history: RefCell::new(None),
        documents: RefCell::new(None),
        quick_translate: RefCell::new(None),
    });
    attach_tray_actions(&glib::MainContext::default(), &session, actions_receiver);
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
            if let Some(service) = session.tray_service() {
                service.teardown();
            }
            let slot = session.quick_translate.borrow();
            if let Some(runtime) = slot.as_ref() {
                runtime.shutdown();
            }
        });
    }
    application.run()
}

fn on_activate(session: &Rc<Session>, app: &libadwaita::Application) {
    *session.application.borrow_mut() = Some(app.clone());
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
                session_for_click.open_empty_settings(&translator_for_click);
            });
    }
    {
        let session_for_click = Rc::clone(session);
        let translator_for_click = Rc::clone(&translator);
        translator
            .widgets
            .empty_catalog
            .open_settings
            .connect_clicked(move |_| {
                session_for_click.open_empty_settings(&translator_for_click);
            });
    }
    let core_source: Arc<Core> = Arc::clone(&session.core);
    let decision_source: Arc<dyn crate::close::CloseDecisionPort> = core_source;
    let coordinator = CloseCoordinator::new(
        decision_source,
        Arc::clone(&session.tray_state),
        Arc::clone(&session.quitting),
        GtkCloseActions::new(
            Rc::clone(&translator),
            app.clone(),
            Arc::clone(&session.core),
            Rc::clone(&session.bridge),
        ),
    );
    coordinator.wire(&translator.widgets.window);
    *session.close.borrow_mut() = Some(coordinator.clone());
    {
        let session_weak = Rc::downgrade(session);
        translator.widgets.window.connect_destroy(move |_| {
            if let Some(session) = session_weak.upgrade() {
                *session.window.borrow_mut() = None;
                *session.close.borrow_mut() = None;
            }
        });
    }
    session.wire_nav_buttons(&translator, app);
    wire_main_shortcuts(session, &translator, &coordinator);
    start_quick_translate_runtime(session, &translator);
    wire_quick_translate(session, &translator);
    apply_saved_startup_settings(session);
    translator.boot();
    translator.window_present();
    translator.focus_input();
    *session.window.borrow_mut() = Some(translator);
}

fn wire_main_shortcuts(
    session: &Rc<Session>,
    translator: &Rc<TranslatorApp>,
    coordinator: &Rc<CloseCoordinator>,
) {
    let settings_session = Rc::clone(session);
    let settings_translator = Rc::clone(translator);
    crate::close::install_main_window_shortcuts(
        &translator.widgets.window,
        coordinator,
        Rc::new(move || {
            settings_session.open_empty_settings(&settings_translator);
        }),
    );
}

fn start_quick_translate_runtime(session: &Rc<Session>, translator: &Rc<TranslatorApp>) {
    let already_running = session.quick_translate.borrow().is_some();
    if already_running {
        return;
    }
    let (notice_sender, notice_receiver) = notices::notice_channel();
    let runtime = Arc::new(QuickTranslateRuntime::new(
        Arc::clone(&session.core),
        session.bridge.runtime_handle(),
        availability_at_startup(),
        notice_sender,
    ));
    if let Err(message) = session.chord_events.attach(Arc::clone(&runtime)) {
        eprintln!("quick translate attach failed: {message}");
        return;
    }
    notices::attach_chord_notice(&glib::MainContext::default(), notice_receiver, translator);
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

fn apply_saved_startup_settings(session: &Rc<Session>) {
    let runtime = session.quick_translate.borrow().clone();
    let core = Arc::clone(&session.core);
    let Some(tray_service) = session.tray_service.get().cloned() else {
        return;
    };
    session.bridge.submit(
        async move { core.settings_get() },
        move |outcome| match outcome {
            Ok(snapshot) => {
                let shortcuts = &snapshot.app.shortcuts;
                if let Some(runtime) = runtime {
                    runtime.apply(
                        shortcuts.quick_translate.as_str(),
                        shortcuts.quick_translate_enabled,
                    );
                }
                tray_service.set_show_tray(snapshot.app.show_tray);
            }
            Err(error) => {
                eprintln!("startup settings load failed: {}", error.category_id());
            }
        },
    );
}

fn attach_tray_actions(
    context: &glib::MainContext,
    session: &Rc<Session>,
    mut receiver: UnboundedReceiver<TrayAction>,
) {
    let session_weak = Rc::downgrade(session);
    context.spawn_local(async move {
        while let Some(action) = receiver.recv().await {
            if let Some(session) = session_weak.upgrade() {
                handle_tray_action(&session, action);
            }
        }
    });
}

fn handle_tray_action(session: &Rc<Session>, action: TrayAction) {
    match action {
        TrayAction::Open => {
            let window = session.window.borrow().clone();
            if let Some(translator) = window {
                translator.window_present();
            }
        }
        TrayAction::QuickTranslate => {
            let window = session.window.borrow().clone();
            let Some(translator) = window else {
                return;
            };
            translator.window_present();
            let core = Arc::clone(&session.core);
            let _ignored = session
                .bridge
                .runtime_handle()
                .spawn_blocking(move || core.quick_translate_now());
        }
        TrayAction::Quit => {
            let coordinator = session.close.borrow().clone();
            if let Some(coordinator) = coordinator {
                coordinator.quit();
            } else {
                session
                    .quitting
                    .store(true, std::sync::atomic::Ordering::SeqCst);
                let application = session.application.borrow().clone();
                if let Some(application) = application {
                    application.quit();
                }
            }
        }
    }
}
