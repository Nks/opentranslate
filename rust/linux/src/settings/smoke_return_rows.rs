#[cfg(test)]
mod return_rows_smoke {
    use std::path::Path;
    use std::rc::Rc;
    use std::sync::Arc;
    use std::time::Duration;

    use glib::timeout_add_local_once;
    use gtk::prelude::*;
    use opentranslate_core::Core;

    use crate::history::{CoreHistoryPort, HistoryPort, HistoryWindow};
    use crate::settings::SettingsWindow;
    use crate::settings::smoke_endpoint::{FakeEndpoint, build_session};
    use crate::smoke_bus;
    use crate::smoke_support::{
        SmokeLog, history_count, pump_for, settle, smoke_data_dir, translate_first_row,
    };

    const SMOKE_ENV: &str = "OPENTRANSLATE_SMOKE_DISPLAY";
    const GIVE_UP_BOUND: Duration = Duration::from_secs(100);
    const STEP_BOUND: Duration = Duration::from_secs(20);
    const SYNC_SETTLE_WAIT: Duration = Duration::from_secs(2);
    const RETURN_SETTLE_WAIT: Duration = Duration::from_secs(6);
    const EARLY_TRANSLATION_CHECK_WAIT: Duration = Duration::from_millis(1200);
    const EDITED_DEBOUNCE: f64 = 3000.0;
    const SCENARIO_TEXT: &str = "cat food";
    const SECOND_TEXT: &str = "fresh milk";
    const EXPECTED_TRANSLATED: &str = "Hola";
    const LANGUAGE_CALLS_AFTER_DEBOUNCE_SAVE: usize = 1;
    const LANGUAGE_CALLS_WITHOUT_A_SAVE: usize = 1;

    #[test]
    fn a_saved_debounce_edit_applies_at_save_and_returning_translates_nothing() {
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
    fn return_from_history_translates_nothing_and_adds_no_row() {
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
        let applied = settle(&context, STEP_BOUND, || {
            translator.state.borrow().debounce_ms == EDITED_DEBOUNCE
        });
        log.check(
            applied,
            "the debounce edit did not reach the main window state",
        );
        pump_for(&context, SYNC_SETTLE_WAIT);
        let saved_translate_calls = endpoint.translate_calls();
        log.check(
            saved_translate_calls == 1,
            &format!(
                "translate requests during the settings save: expected 1, found {saved_translate_calls}"
            ),
        );
        window.widgets.window.close();
        pump_for(&context, RETURN_SETTLE_WAIT);
        log.check(
            translator.state.borrow().translated_text == EXPECTED_TRANSLATED,
            "returning from settings changed the translation on screen",
        );
        check_no_return_translation(log, &core, &endpoint, LANGUAGE_CALLS_AFTER_DEBOUNCE_SAVE);
        translator.widgets.input.view.buffer().set_text(SECOND_TEXT);
        pump_for(&context, EARLY_TRANSLATION_CHECK_WAIT);
        let early_calls = endpoint.translate_calls();
        log.check(
            early_calls == 1,
            &format!("the next translation ran before the edited debounce elapsed: {early_calls}"),
        );
        let second_row = settle(&context, STEP_BOUND, || {
            endpoint.translate_calls() == 2 && history_count(&core) == Some(2)
        });
        log.check(
            second_row,
            "the next translation did not run with the edited debounce",
        );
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
        let port: Rc<dyn HistoryPort> =
            Rc::new(CoreHistoryPort::new(Arc::clone(&core), Rc::clone(&bridge)));
        let history = HistoryWindow::new(app, port, Rc::new(|_entry| {}));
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
        log.check(
            translator.state.borrow().source_text == SCENARIO_TEXT
                && translator.state.borrow().translated_text == EXPECTED_TRANSLATED,
            "returning from history changed the editor contents",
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
                "history rows after returning to the translator: expected 1, found {}",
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
