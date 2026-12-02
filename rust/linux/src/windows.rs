use std::rc::Rc;
use std::sync::Arc;

use gtk::prelude::*;

use crate::app::Session;
use crate::controller::TranslatorApp;
use crate::documents::DocumentsWindow;
use crate::history::{CoreHistoryPort, HistoryWindow};
use crate::settings::SettingsWindow;

impl Session {
    pub(crate) fn wire_nav_buttons(
        self: &Rc<Self>,
        translator: &Rc<TranslatorApp>,
        app: &libadwaita::Application,
    ) {
        {
            let session_for_click = Rc::clone(self);
            let translator_for_click = Rc::clone(translator);
            translator
                .widgets
                .header
                .settings
                .connect_clicked(move |_| {
                    let settings = session_for_click.settings_window(&translator_for_click);
                    settings.show();
                });
        }
        {
            let session_for_click = Rc::clone(self);
            let translator_for_click = Rc::clone(translator);
            let app_for_click = app.clone();
            translator.widgets.header.history.connect_clicked(move |_| {
                let history =
                    session_for_click.history_window(&translator_for_click, &app_for_click);
                history.show_window();
            });
        }
        {
            let session_for_click = Rc::clone(self);
            let translator_for_click = Rc::clone(translator);
            let app_for_click = app.clone();
            translator
                .widgets
                .header
                .documents
                .connect_clicked(move |_| {
                    let documents =
                        session_for_click.documents_window(&translator_for_click, &app_for_click);
                    documents.show_window();
                });
        }
    }

    pub(crate) fn open_empty_settings(self: &Rc<Self>, translator: &Rc<TranslatorApp>) {
        let settings = self.settings_window(translator);
        settings.show();
    }

    pub(crate) fn settings_window(
        self: &Rc<Self>,
        translator: &Rc<TranslatorApp>,
    ) -> Rc<SettingsWindow> {
        let existing = self.settings.borrow().clone();
        if let Some(existing) = existing {
            return existing;
        }
        let unavailable_note = self
            .quick_translate
            .borrow()
            .as_ref()
            .and_then(|runtime| runtime.unavailable_note());
        let created = SettingsWindow::new(
            Arc::clone(&self.core),
            Rc::clone(&self.bridge),
            Rc::clone(translator),
            unavailable_note,
            Arc::clone(&self.tray_state),
            Arc::clone(&self.quitting),
        );
        created.wire_signals();
        *self.settings.borrow_mut() = Some(Rc::clone(&created));
        created
    }

    pub(crate) fn history_window(
        self: &Rc<Self>,
        translator: &Rc<TranslatorApp>,
        app: &libadwaita::Application,
    ) -> Rc<HistoryWindow> {
        let existing = self.history.borrow().clone();
        if let Some(existing) = existing {
            return existing;
        }
        let port: Rc<dyn crate::history::HistoryPort> = Rc::new(CoreHistoryPort::new(
            Arc::clone(&self.core),
            Rc::clone(&self.bridge),
        ));
        let reopen_target = Rc::clone(translator);
        let back_target = Rc::clone(translator);
        let created = HistoryWindow::new(
            app,
            port,
            Rc::new(move |entry| {
                reopen_target.apply_reopen(&entry);
                reopen_target.window_present();
            }),
            Rc::new(move || back_target.boot()),
        );
        created.wire_signals();
        *self.history.borrow_mut() = Some(Rc::clone(&created));
        created
    }

    pub(crate) fn documents_window(
        self: &Rc<Self>,
        translator: &Rc<TranslatorApp>,
        app: &libadwaita::Application,
    ) -> Rc<DocumentsWindow> {
        let existing = self.documents.borrow().clone();
        if let Some(existing) = existing {
            return existing;
        }
        let open_session = Rc::clone(self);
        let open_translator = Rc::clone(translator);
        let created = DocumentsWindow::new(
            Arc::clone(&self.core),
            Rc::clone(&self.bridge),
            app,
            Rc::clone(translator),
            Rc::new(crate::documents::GioFolderRevealer),
            Rc::new(move || {
                let settings = open_session.settings_window(&open_translator);
                settings.show();
            }),
        );
        created.wire_signals();
        *self.documents.borrow_mut() = Some(Rc::clone(&created));
        created
    }
}
