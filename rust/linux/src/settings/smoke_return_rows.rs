#[cfg(test)]
mod return_rows_smoke {
    use std::path::Path;
    use std::rc::Rc;
    use std::sync::Arc;
    use std::time::Duration;

    use glib::timeout_add_local_once;
    use gtk::prelude::*;
    use opentranslate_core::Core;

    use crate::controller::TranslatorApp;
    use crate::history::{CoreHistoryPort, HistoryPort, HistoryWindow};
    use crate::settings::SettingsWindow;
    use crate::settings::smoke_endpoint::{FakeEndpoint, build_session};
    use crate::smoke_bus;
    use crate::smoke_support::{SmokeLog, history_count, pump_for, settle, smoke_data_dir};

    const SMOKE_ENV: &str = "OPENTRANSLATE_SMOKE_DISPLAY";
    const GIVE_UP_BOUND: Duration = Duration::from_secs(100);
    const STEP_BOUND: Duration = Duration::from_secs(20);
    const RELOAD_SETTLE_WAIT: Duration = Duration::from_secs(2);
    const RETURN_SETTLE_WAIT: Duration = Duration::from_secs(6);
    const EDITED_DEBOUNCE: f64 = 500.0;
    const SCENARIO_TEXT: &str = "cat food";
    const EXPECTED_TRANSLATED: &str = "Hola";

    #[test]
    fn close_settings_after_a_debounce_edit_records_a_second_translation_row() {
        if std::env::var(SMOKE_ENV).is_err() {
            return;
        }
        match smoke_bus::private_session_bus() {
            Ok(bus) => {
                eprintln!("return-settings smoke runs on the private session bus {bus}");
            }
            Err(reason) => {
                eprintln!("return-settings smoke refuses to run: {reason}");
                return;
            }
        }
        let data_dir = smoke_data_dir("return-settings");
        let log = Rc::new(SmokeLog::default());
        let application = libadwaita::Application::new(
            Some("com.opentranslate.desktop.smoke.translator.rn.gtkfind4retset"),
            gtk::gio::ApplicationFlags::NON_UNIQUE,
        );
        {
            let log = Rc::clone(&log);
            let data_dir = data_dir.clone();
            application.connect_activate(move |app| {
                run_steps_settings(app, &log, &data_dir);
            });
        }
        let _ignored = application.run_with_args(&["opentranslate-linux-smoke-return-settings"]);
        let problems = log.problems();
        let _ignored = std::fs::remove_dir_all(&data_dir);
        assert!(
            problems.is_empty(),
            "return-settings smoke problems: {problems:?}"
        );
    }

    #[test]
    fn return_from_history_after_one_translation_records_a_second_row() {
        if std::env::var(SMOKE_ENV).is_err() {
            return;
        }
        match smoke_bus::private_session_bus() {
            Ok(bus) => {
                eprintln!("return-history smoke runs on the private session bus {bus}");
            }
            Err(reason) => {
                eprintln!("return-history smoke refuses to run: {reason}");
                return;
            }
        }
        let data_dir = smoke_data_dir("return-history");
        let log = Rc::new(SmokeLog::default());
        let application = libadwaita::Application::new(
            Some("com.opentranslate.desktop.smoke.translator.rn.gtkfind4rethis"),
            gtk::gio::ApplicationFlags::NON_UNIQUE,
        );
        {
            let log = Rc::clone(&log);
            let data_dir = data_dir.clone();
            application.connect_activate(move |app| {
                run_steps_history(app, &log, &data_dir);
            });
        }
        let _ignored = application.run_with_args(&["opentranslate-linux-smoke-return-history"]);
        let problems = log.problems();
        let _ignored = std::fs::remove_dir_all(&data_dir);
        assert!(
            problems.is_empty(),
            "return-history smoke problems: {problems:?}"
        );
    }

    fn run_steps_settings(app: &libadwaita::Application, log: &Rc<SmokeLog>, data_dir: &Path) {
        let Some((endpoint, core, translator, bridge)) = build_session(log, data_dir, app) else {
            app.quit();
            return;
        };
        let app_deadline = app.clone();
        timeout_add_local_once(GIVE_UP_BOUND, move || {
            app_deadline.quit();
        });
        let context = glib::MainContext::default();
        if !translate_once(&context, log, &translator, &core) {
            app.quit();
            return;
        }
        let tray = Arc::new(crate::tray::TrayState::new());
        let window = SettingsWindow::new(
            Arc::clone(&core),
            bridge,
            Rc::clone(&translator),
            None,
            tray,
            Arc::new(std::sync::atomic::AtomicBool::new(false)),
        );
        window.wire_signals();
        window.show();
        let loaded = settle(&context, STEP_BOUND, || {
            window.session.state.borrow().loaded
        });
        if !loaded {
            log.check(false, "the settings session never loaded");
            app.quit();
            return;
        }
        window
            .widgets
            .general
            .debounce_spin
            .set_value(EDITED_DEBOUNCE);
        let reloaded = settle(&context, STEP_BOUND, || {
            translator.state.borrow().debounce_ms == EDITED_DEBOUNCE
        });
        log.check(
            reloaded,
            "the debounce edit did not reach the main window state",
        );
        pump_for(&context, RELOAD_SETTLE_WAIT);
        let saved_translate_calls = endpoint.translate_calls();
        log.check(
            saved_translate_calls == 1,
            &format!(
                "translate requests during the settings save: expected 1, found {saved_translate_calls}"
            ),
        );
        window.widgets.window.close();
        pump_for(&context, RETURN_SETTLE_WAIT);
        check_second_translation_on_return(log, &core, &endpoint, 3);
        app.quit();
    }

    fn run_steps_history(app: &libadwaita::Application, log: &Rc<SmokeLog>, data_dir: &Path) {
        let Some((endpoint, core, translator, bridge)) = build_session(log, data_dir, app) else {
            app.quit();
            return;
        };
        let app_deadline = app.clone();
        timeout_add_local_once(GIVE_UP_BOUND, move || {
            app_deadline.quit();
        });
        let context = glib::MainContext::default();
        if !translate_once(&context, log, &translator, &core) {
            app.quit();
            return;
        }
        let port: Rc<dyn HistoryPort> =
            Rc::new(CoreHistoryPort::new(Arc::clone(&core), Rc::clone(&bridge)));
        let back_target = Rc::clone(&translator);
        let history = HistoryWindow::new(
            app,
            port,
            Rc::new(|_entry| {}),
            Rc::new(move || back_target.boot()),
        );
        history.wire_signals();
        history.show_window();
        let row_shown = settle(&context, STEP_BOUND, || {
            history.widgets.list.row_at_index(0).is_some()
        });
        log.check(
            row_shown,
            "the stored row did not render in the history window",
        );
        history.widgets.window.close();
        pump_for(&context, RETURN_SETTLE_WAIT);
        check_second_translation_on_return(log, &core, &endpoint, 2);
        app.quit();
    }

    fn translate_once(
        context: &glib::MainContext,
        log: &Rc<SmokeLog>,
        translator: &Rc<TranslatorApp>,
        core: &Arc<Core>,
    ) -> bool {
        let ready = settle(context, STEP_BOUND, || {
            let state = translator.state.borrow();
            state.can_translate() && !state.provider_loading
        });
        if !ready {
            log.check(false, "the provider session never became ready");
            return false;
        }
        translator
            .widgets
            .input
            .view
            .buffer()
            .set_text(SCENARIO_TEXT);
        let translated = settle(context, STEP_BOUND, || {
            let state = translator.state.borrow();
            state.translated_text == EXPECTED_TRANSLATED && !state.translate_loading
        });
        log.check(translated, "the typed text produced its translation");
        let stored = settle(context, STEP_BOUND, || history_count(core) == Some(1));
        log.check(stored, "the one typed translation stored one history row");
        translated && stored
    }

    fn check_second_translation_on_return(
        log: &Rc<SmokeLog>,
        core: &Arc<Core>,
        endpoint: &FakeEndpoint,
        expected_language_calls: usize,
    ) {
        let rows = history_count(core);
        log.check(
            rows == Some(2),
            &format!(
                "history rows after returning to the translator: expected 2, found {}",
                rows.unwrap_or_default()
            ),
        );
        let translate_calls = endpoint.translate_calls();
        log.check(
            translate_calls == 2,
            &format!("translate requests: expected 2, found {translate_calls}"),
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
