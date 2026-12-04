use std::rc::Rc;
use std::sync::Arc;

use gtk::prelude::*;
use tokio::sync::mpsc::UnboundedReceiver;

use crate::app::Session;
use crate::quick_translate::availability::availability_at_startup;
use crate::quick_translate::clipboard::{attach_clipboard_reader, default_clipboard};
use crate::quick_translate::notices::{self, notice_channel};
use crate::quick_translate::{QuickTranslateRuntime, attach_text_delivery, delivery_channel};
use crate::tray::TrayAction;

pub(crate) fn start_quick_translate_runtime(
    session: &Rc<Session>,
    translator: &Rc<crate::controller::TranslatorApp>,
) {
    let already_running = session.quick_translate.borrow().is_some();
    if already_running {
        return;
    }
    let (notice_sender, notice_receiver) = notice_channel();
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

pub(crate) fn wire_quick_translate(
    session: &Rc<Session>,
    translator: &Rc<crate::controller::TranslatorApp>,
) {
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

pub(crate) fn apply_saved_startup_settings(session: &Rc<Session>) {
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

pub(crate) fn attach_tray_actions(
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
