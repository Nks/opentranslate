#[cfg(test)]
mod return_documents_smoke {
    use std::path::Path;
    use std::rc::Rc;
    use std::sync::Arc;
    use std::time::Duration;

    use glib::timeout_add_local_once;
    use gtk::prelude::*;
    use opentranslate_core::Core;

    use crate::documents::{DocumentsWindow, GioFolderRevealer};
    use crate::settings::smoke_endpoint::{FakeEndpoint, build_session};
    use crate::smoke_bus;
    use crate::smoke_support::{
        SmokeLog, history_count, pump_for, settle, smoke_data_dir, translate_first_row,
    };

    const SMOKE_ENV: &str = "OPENTRANSLATE_SMOKE_DISPLAY";
    const SMOKE_APP_NAME: &str = "opentranslate-linux-smoke-return-documents";
    const GIVE_UP_BOUND: Duration = Duration::from_secs(100);
    const STEP_BOUND: Duration = Duration::from_secs(20);
    const SUPPORT_SETTLE_WAIT: Duration = Duration::from_secs(2);
    const RETURN_SETTLE_WAIT: Duration = Duration::from_secs(6);
    const SCENARIO_TEXT: &str = "cat food";
    const EXPECTED_TRANSLATED: &str = "Hola";
    const LANGUAGE_CALLS_WITHOUT_A_SAVE: usize = 1;

    #[test]
    fn return_from_documents_translates_nothing_and_adds_no_row() {
        if std::env::var(SMOKE_ENV).is_err() {
            return;
        }
        match smoke_bus::private_session_bus() {
            Ok(bus) => {
                eprintln!("return-documents smoke runs on the private session bus {bus}");
            }
            Err(reason) => {
                eprintln!("return-documents smoke refuses to run: {reason}");
                return;
            }
        }
        let data_dir = smoke_data_dir("return-documents");
        let log = Rc::new(SmokeLog::default());
        let application = libadwaita::Application::new(
            Some("com.opentranslate.desktop.smoke.return-documents"),
            gtk::gio::ApplicationFlags::NON_UNIQUE,
        );
        {
            let log = Rc::clone(&log);
            let data_dir = data_dir.clone();
            application.connect_activate(move |app| {
                run_steps(app, &log, &data_dir);
            });
        }
        let _ignored = application.run_with_args(&[SMOKE_APP_NAME]);
        let problems = log.problems();
        let _ignored = std::fs::remove_dir_all(&data_dir);
        assert!(
            problems.is_empty(),
            "return-documents smoke problems: {problems:?}"
        );
    }

    fn run_steps(app: &libadwaita::Application, log: &Rc<SmokeLog>, data_dir: &Path) {
        let Some((endpoint, core, translator, bridge)) = build_session(log, data_dir, app) else {
            app.quit();
            return;
        };
        let app_deadline = app.clone();
        timeout_add_local_once(GIVE_UP_BOUND, move || {
            app_deadline.quit();
        });
        let context = glib::MainContext::default();
        if !translate_first_row(
            &context,
            log,
            &translator,
            &core,
            SCENARIO_TEXT,
            EXPECTED_TRANSLATED,
        ) {
            app.quit();
            return;
        }
        let documents = DocumentsWindow::new(
            core.clone(),
            Rc::clone(&bridge),
            app,
            Rc::clone(&translator),
            Rc::new(GioFolderRevealer),
            Rc::new(|| {}),
        );
        documents.wire_signals();
        documents.show_window();
        let opened = settle(&context, STEP_BOUND, || {
            documents.widgets.window.is_visible()
        });
        if !opened {
            log.check(false, "the documents window never showed");
            app.quit();
            return;
        }
        pump_for(&context, SUPPORT_SETTLE_WAIT);
        documents.widgets.window.close();
        pump_for(&context, RETURN_SETTLE_WAIT);
        log.check(
            translator.state.borrow().translated_text == EXPECTED_TRANSLATED,
            "returning from documents changed the translation on screen",
        );
        check_no_return_translation(log, &core, &endpoint, LANGUAGE_CALLS_WITHOUT_A_SAVE);
        app.quit();
    }

    fn check_no_return_translation(
        log: &Rc<SmokeLog>,
        core: &Arc<Core>,
        endpoint: &FakeEndpoint,
        expected_language_calls: usize,
    ) {
        let rows = history_count(core);
        log.check(
            rows == Some(1),
            &format!(
                "history rows after returning from Documents: expected 1, found {}",
                rows.unwrap_or_default()
            ),
        );
        let translate_calls = endpoint.translate_calls();
        log.check(
            translate_calls == 1,
            &format!("translate requests after returning: expected 1, found {translate_calls}"),
        );
        let language_calls = endpoint.language_calls();
        log.check(
            language_calls == expected_language_calls,
            &format!(
                "language discovery requests: expected {expected_language_calls}, found {language_calls}"
            ),
        );
    }
}
