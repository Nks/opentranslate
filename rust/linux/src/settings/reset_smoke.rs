#[cfg(test)]
mod reset_display_smoke {
    use std::cell::RefCell;
    use std::path::Path;
    use std::rc::Rc;
    use std::sync::Arc;
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    use glib::timeout_add_local_once;
    use gtk::prelude::*;
    use opentranslate_core::Core;
    use opentranslate_core::types::history::{HistoryAddRequest, HistoryListRequest};
    use opentranslate_core::types::secrets::{SecretsSetRequest, SecretsTestRequest};
    use opentranslate_core::types::settings::{AppSettingsPatch, SettingsPatch, Theme};

    use crate::bridge::AsyncBridge;
    use crate::controller::TranslatorApp;
    use crate::settings::SettingsWindow;
    use crate::settings::copy;
    use crate::smoke_bus;
    use crate::smoke_support::{SmokeLog, build_core, toast_present};

    const SMOKE_ENV: &str = "OPENTRANSLATE_SMOKE_DISPLAY";
    const SMOKE_APP_NAME: &str = "opentranslate-linux-smoke-reset";
    const COMPLETION_BOUND: Duration = Duration::from_secs(15);
    const GIVE_UP_BOUND: Duration = Duration::from_secs(40);

    #[test]
    fn confirmed_reset_finishes_promptly_and_keeps_history_and_keys() {
        if std::env::var(SMOKE_ENV).is_err() {
            return;
        }
        match smoke_bus::private_session_bus() {
            Ok(bus) => {
                eprintln!("reset smoke runs on the private session bus {bus} the harness created");
            }
            Err(reason) => {
                eprintln!("reset smoke refuses to run: {reason}");
                return;
            }
        }
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let data_dir = std::path::PathBuf::from(format!(
            "/tmp/translator-rn-gtkfind2-reset-smoke-{}-{nanos}",
            std::process::id()
        ));
        let log = Rc::new(SmokeLog::default());
        let application = libadwaita::Application::new(
            Some("com.opentranslate.desktop.smoke.translator.rn.gtkreset"),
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
        assert!(problems.is_empty(), "reset smoke problems: {problems:?}");
    }

    fn build_scaffold(log: &Rc<SmokeLog>, data_dir: &Path) -> Option<Arc<Core>> {
        let core = build_core(log, data_dir)?;
        if seed_history_and_key(log, &core).is_err() {
            return None;
        }
        let theme_patch = SettingsPatch {
            app: Some(AppSettingsPatch {
                theme: Some(Theme::Dark),
                ..AppSettingsPatch::default()
            }),
            ..SettingsPatch::default()
        };
        if core.settings_update(&theme_patch).is_err() {
            log.check(false, "smoke could not store the dark theme");
            return None;
        }
        Some(core)
    }

    fn run_steps(app: &libadwaita::Application, log: &Rc<SmokeLog>, data_dir: &Path) {
        let Some(core) = build_scaffold(log, data_dir) else {
            app.quit();
            return;
        };
        let bridge = match AsyncBridge::new(&glib::MainContext::default()) {
            Ok(bridge) => Rc::new(bridge),
            Err(message) => {
                log.check(false, &format!("smoke async bridge failed: {message}"));
                app.quit();
                return;
            }
        };
        let translator = TranslatorApp::new(Arc::clone(&core), Rc::clone(&bridge), app);
        translator.boot();
        let tray = Arc::new(crate::tray::TrayState::new());
        let window = SettingsWindow::new(
            Arc::clone(&core),
            Rc::clone(&bridge),
            translator,
            None,
            Arc::clone(&tray),
            Arc::new(std::sync::atomic::AtomicBool::new(false)),
        );
        window.wire_signals();
        window.show();
        let app_deadline = app.clone();
        timeout_add_local_once(GIVE_UP_BOUND, move || {
            app_deadline.quit();
        });
        watch_reset(app, log, &core, &window);
    }

    fn watch_reset(
        app: &libadwaita::Application,
        log: &Rc<SmokeLog>,
        core: &Arc<Core>,
        window: &Rc<SettingsWindow>,
    ) {
        let started = Rc::new(RefCell::new(None::<Instant>));
        {
            let log = Rc::clone(log);
            let app = app.clone();
            let core = Arc::clone(core);
            let window = Rc::clone(window);
            let started = Rc::clone(&started);
            glib::timeout_add_local(Duration::from_millis(100), move || {
                if !window.session.state.borrow().loaded {
                    return glib::ControlFlow::Continue;
                }
                if started.borrow().is_none() {
                    window
                        .widgets
                        .advanced
                        .reset_button
                        .emit_by_name::<()>("clicked", &[]);
                    let Some(dialog) = window.reset_dialog.borrow().clone() else {
                        log.check(false, "reset dialog did not open");
                        app.quit();
                        return glib::ControlFlow::Break;
                    };
                    *started.borrow_mut() = Some(Instant::now());
                    dialog.response(gtk::ResponseType::Ok);
                    return glib::ControlFlow::Continue;
                }
                let elapsed = started
                    .borrow()
                    .map_or(Duration::ZERO, |started_at| started_at.elapsed());
                let closed = window.reset_dialog.borrow().is_none();
                let toast_shown = toast_present(&window.widgets.window, copy::RESET_SUCCESS_TOAST);
                if !closed || !toast_shown {
                    return glib::ControlFlow::Continue;
                }
                log.check(
                    elapsed <= COMPLETION_BOUND,
                    &format!("reset completion took {elapsed:?}, beyond the bound"),
                );
                check_state_kept(&log, &core);
                app.quit();
                glib::ControlFlow::Break
            });
        }
    }

    fn seed_history_and_key(log: &Rc<SmokeLog>, core: &Arc<Core>) -> Result<(), ()> {
        let add = HistoryAddRequest {
            source_text: "cat food".to_owned(),
            translated_text: "Hola".to_owned(),
            source_language_code: "en".to_owned(),
            target_language_code: "ru".to_owned(),
            provider: "libretranslate".to_owned(),
        };
        if core.history_add(&add).is_err() {
            log.check(false, "smoke could not seed a history row");
            return Err(());
        }
        let secret = SecretsSetRequest {
            provider_id: "libretranslate".to_owned(),
            secret: "smoke-probe-key".to_owned(),
        };
        if core.secrets_set(&secret).is_err() {
            log.check(false, "smoke could not seed a key");
            return Err(());
        }
        Ok(())
    }

    fn check_state_kept(log: &Rc<SmokeLog>, core: &Arc<Core>) {
        let rows = core
            .history_list(&HistoryListRequest::default())
            .map(|entries| entries.len());
        log.check(
            rows.is_ok_and(|count| count == 1),
            "translation history survived the reset",
        );
        let kept = core
            .secrets_test(&SecretsTestRequest {
                provider_id: "libretranslate".to_owned(),
            })
            .is_ok_and(|response| response.present);
        log.check(kept, "the stored key survived the reset");
        let back_to_defaults = core
            .settings_get()
            .is_ok_and(|snapshot| snapshot.app.theme == Theme::System);
        log.check(back_to_defaults, "settings returned to defaults");
    }
}
