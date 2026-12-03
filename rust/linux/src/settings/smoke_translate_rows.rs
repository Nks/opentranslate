#[cfg(test)]
mod translate_rows_smoke {
    use std::path::Path;
    use std::rc::Rc;
    use std::sync::Arc;
    use std::time::Duration;

    use glib::timeout_add_local_once;
    use gtk::prelude::*;
    use libadwaita::prelude::*;
    use opentranslate_core::Core;
    use opentranslate_core::types::history::HistoryListRequest;
    use opentranslate_core::types::settings::Theme;

    use crate::settings::SettingsWindow;
    use crate::settings::copy;
    use crate::settings::smoke_endpoint::{FakeEndpoint, build_session};
    use crate::smoke_bus;
    use crate::smoke_support::{
        SmokeLog, history_count, pump_for, settle, smoke_data_dir, toast_present,
    };

    const SMOKE_ENV: &str = "OPENTRANSLATE_SMOKE_DISPLAY";
    const SMOKE_APP_NAME: &str = "opentranslate-linux-smoke-translate-rows";
    const GIVE_UP_BOUND: Duration = Duration::from_secs(100);
    const STEP_BOUND: Duration = Duration::from_secs(20);
    const POST_RESET_WAIT: Duration = Duration::from_secs(5);
    const SYNC_SETTLE_WAIT: Duration = Duration::from_secs(3);
    const THEME_DARK_INDEX: u32 = 2;
    const EDITED_DEBOUNCE: f64 = 500.0;
    const TYPED_API_KEY: &str = "test-libre-key";
    const SCENARIO_TEXT: &str = "cat food";
    const EXPECTED_TRANSLATED: &str = "Hola";

    #[test]
    fn one_translation_then_debounce_edit_and_reset_records_one_history_row() {
        if std::env::var(SMOKE_ENV).is_err() {
            return;
        }
        match smoke_bus::private_session_bus() {
            Ok(bus) => {
                eprintln!("translate-rows smoke runs on the private session bus {bus}");
            }
            Err(reason) => {
                eprintln!("translate-rows smoke refuses to run: {reason}");
                return;
            }
        }
        let data_dir = smoke_data_dir("rows");
        let log = Rc::new(SmokeLog::default());
        let application = libadwaita::Application::new(
            Some("com.opentranslate.desktop.smoke.translator.rn.gtkfind4rows"),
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
            "translate-rows smoke problems: {problems:?}"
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
        let ready = settle(&context, STEP_BOUND, || {
            let state = translator.state.borrow();
            state.can_translate() && !state.provider_loading
        });
        if !ready {
            log.check(false, "the provider session never became ready");
            app.quit();
            return;
        }
        translator
            .widgets
            .input
            .view
            .buffer()
            .set_text(SCENARIO_TEXT);
        let translated = settle(&context, STEP_BOUND, || {
            let state = translator.state.borrow();
            state.translated_text == EXPECTED_TRANSLATED && !state.translate_loading
        });
        log.check(translated, "the typed text produced its translation");
        let typed_row_count = settle(&context, STEP_BOUND, || history_count(&core) == Some(1));
        log.check(
            typed_row_count,
            "the one typed translation stored one history row",
        );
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
        type_the_scenario_edits(&window);
        let applied = settle(&context, STEP_BOUND, || {
            translator.state.borrow().debounce_ms == EDITED_DEBOUNCE
        });
        log.check(
            applied,
            "the debounce edit did not reach the main window state",
        );
        pump_for(&context, SYNC_SETTLE_WAIT);
        window
            .widgets
            .advanced
            .reset_button
            .emit_by_name::<()>("clicked", &[]);
        let Some(dialog) = window.reset_dialog.borrow().clone() else {
            log.check(false, "reset dialog did not open");
            app.quit();
            return;
        };
        dialog.response(gtk::ResponseType::Ok);
        drop(dialog);
        let reset_done = settle(&context, STEP_BOUND, || {
            window.reset_dialog.borrow().is_none()
                && toast_present(&window.widgets.window, copy::RESET_SUCCESS_TOAST)
        });
        log.check(reset_done, "the reset did not finish with its toast");
        window.widgets.window.close();
        pump_for(&context, POST_RESET_WAIT);
        check_one_recorded_row(log, &core, &endpoint);
        app.quit();
    }

    fn type_the_scenario_edits(window: &Rc<SettingsWindow>) {
        window
            .widgets
            .general
            .theme_combo
            .set_selected(THEME_DARK_INDEX);
        window
            .widgets
            .general
            .debounce_spin
            .set_value(EDITED_DEBOUNCE);
        let libre = window
            .widgets
            .providers
            .iter()
            .find(|controls| controls.id == "libretranslate");
        if let Some(secret) = libre.and_then(|controls| controls.secrets.first()) {
            secret.entry.set_text(TYPED_API_KEY);
        }
        window
            .widgets
            .window
            .set_visible_page(&window.widgets.advanced.page);
    }

    fn check_one_recorded_row(log: &Rc<SmokeLog>, core: &Arc<Core>, endpoint: &FakeEndpoint) {
        let rows = history_count(core);
        log.check(
            rows == Some(1),
            &format!(
                "history rows after the sequence: expected 1, found {}",
                rows.unwrap_or_default()
            ),
        );
        let translate_calls = endpoint.translate_calls();
        log.check(
            translate_calls == 1,
            &format!("translate requests: expected 1, found {translate_calls}"),
        );
        let language_calls = endpoint.language_calls();
        log.check(
            language_calls == 2,
            &format!(
                "language discovery requests: expected 2 (boot plus the active key save), found {language_calls}"
            ),
        );
        let stored_codes = core
            .history_list(&HistoryListRequest::default())
            .is_ok_and(|entries| {
                entries.first().is_some_and(|entry| {
                    entry.source_language_code == "es"
                        && entry.target_language_code == "ru"
                        && entry.provider == "libretranslate"
                })
            });
        log.check(
            stored_codes,
            "the stored row lost its provider or language codes",
        );
        let back_to_defaults = core
            .settings_get()
            .is_ok_and(|snapshot| snapshot.app.theme == Theme::System);
        log.check(back_to_defaults, "settings did not return to defaults");
    }
}
