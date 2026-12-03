#[cfg(test)]
mod main_window_ctrl_w_smoke {
    use std::path::{Path, PathBuf};
    use std::rc::Rc;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::thread;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use gtk::prelude::*;
    use opentranslate_core::types::settings::{AppSettingsPatch, CloseBehavior, SettingsPatch};

    use crate::bridge::AsyncBridge;
    use crate::close::{self, CloseCoordinator, GtkCloseActions};
    use crate::controller::TranslatorApp;
    use crate::copy;
    use crate::smoke_press::press_ctrl_w;
    use crate::smoke_support::{
        SmokeLog, build_core, settle, toplevel_button, toplevel_contains_text,
    };

    const SMOKE_ENV: &str = "OPENTRANSLATE_SMOKE_DISPLAY";
    const SMOKE_APP_ID: &str = "com.opentranslate.desktop.smoke.translator.rn.gtkclose.ctrlw";
    const SETTLE_BOUND: Duration = Duration::from_secs(8);
    const MAP_BOUND: Duration = Duration::from_secs(4);

    struct CloseCase {
        translator: Rc<TranslatorApp>,
        quitting: Arc<AtomicBool>,
    }

    #[test]
    fn ctrl_w_with_an_active_tray_presents_the_close_dialog() {
        run_case("ctrlwask", "ask", true, ask_checks);
    }

    #[test]
    fn ctrl_w_with_an_inactive_tray_quits_the_app() {
        run_case("ctrlwinactive", "ask", false, inactive_tray_checks);
    }

    #[test]
    fn ctrl_w_with_hide_behavior_hides_the_window() {
        run_case("ctrlwhide", "hide", true, hide_behavior_checks);
    }

    #[test]
    fn ctrl_w_with_active_tray_and_quit_behavior_quits_the_app() {
        run_case("ctrlwquit", "quit", true, quit_behavior_checks);
    }

    fn run_case(
        tag: &str,
        behavior: &str,
        tray_registered: bool,
        check: fn(&Rc<SmokeLog>, &Rc<TranslatorApp>, &AtomicBool),
    ) {
        if std::env::var(SMOKE_ENV).is_err() {
            return;
        }
        let data_dir = smoke_data_dir(tag);
        let log = Rc::new(SmokeLog::default());
        let process_name = format!("opentranslate-linux-smoke-{tag}");
        let application = libadwaita::Application::new(
            Some(SMOKE_APP_ID),
            gtk::gio::ApplicationFlags::NON_UNIQUE,
        );
        {
            let log = Rc::clone(&log);
            let data_dir = data_dir.clone();
            let wm_name = process_name.clone();
            let behavior = behavior.to_owned();
            application.connect_activate(move |app| {
                match build_case(app, &log, &data_dir, tray_registered, &behavior) {
                    Some(case) => {
                        let synth = thread::spawn({
                            let synth_name = wm_name.clone();
                            move || press_ctrl_w(&synth_name)
                        });
                        check(&log, &case.translator, &case.quitting);
                        match synth.join() {
                            Ok(Ok(())) => {}
                            Ok(Err(reason)) => {
                                log.check(false, &format!("smoke key synthesis failed: {reason}"));
                            }
                            Err(_) => log.check(false, "smoke key synthesis thread panicked"),
                        }
                    }
                    None => log.check(false, "the ctrl+w smoke case could not be built"),
                }
                app.quit();
            });
        }
        let _ignored = application.run_with_args(&[process_name.as_str()]);
        let problems = log.problems();
        let _ignored = std::fs::remove_dir_all(&data_dir);
        assert!(
            problems.is_empty(),
            "ctrl+w {tag} smoke problems: {problems:?}"
        );
    }

    fn build_case(
        app: &libadwaita::Application,
        log: &Rc<SmokeLog>,
        data_dir: &Path,
        tray_registered: bool,
        behavior: &str,
    ) -> Option<CloseCase> {
        let core = build_core(log, data_dir)?;
        let bridge = match AsyncBridge::new(&glib::MainContext::default()) {
            Ok(bridge) => Rc::new(bridge),
            Err(message) => {
                log.check(false, &format!("smoke async bridge failed: {message}"));
                return None;
            }
        };
        if behavior != "ask" {
            let patch = SettingsPatch {
                app: Some(AppSettingsPatch {
                    close_behavior: Some(match behavior {
                        "hide" => CloseBehavior::Hide,
                        _ => CloseBehavior::Quit,
                    }),
                    ..AppSettingsPatch::default()
                }),
                ..SettingsPatch::default()
            };
            if let Err(error) = core.settings_update(&patch) {
                log.check(
                    false,
                    &format!(
                        "smoke close behavior update failed: {}",
                        error.category_id()
                    ),
                );
                return None;
            }
        }
        let translator = TranslatorApp::new(Arc::clone(&core), Rc::clone(&bridge), app);
        translator.boot();
        let tray = Arc::new(crate::tray::TrayState::new());
        tray.set_show_tray(true);
        if tray_registered {
            tray.set_registered(true);
        }
        let quitting = Arc::new(AtomicBool::new(false));
        let core_source: Arc<opentranslate_core::Core> = Arc::clone(&core);
        let decision_source: Arc<dyn close::CloseDecisionPort> = core_source;
        let actions = GtkCloseActions::new(
            Rc::clone(&translator),
            app.clone(),
            Arc::clone(&core),
            Rc::clone(&bridge),
        );
        let coordinator =
            CloseCoordinator::new(decision_source, tray, Arc::clone(&quitting), actions);
        coordinator.wire(&translator.widgets.window);
        close::install_main_window_shortcuts(
            &translator.widgets.window,
            &coordinator,
            Rc::new(|| {}),
        );
        translator.window_present();
        translator.focus_input();
        settle(&glib::MainContext::default(), MAP_BOUND, || {
            translator.widgets.window.is_visible()
        });
        log.check(
            translator.widgets.window.is_visible(),
            "the smoke main window is visible before the key press",
        );
        Some(CloseCase {
            translator,
            quitting,
        })
    }

    fn ask_checks(log: &Rc<SmokeLog>, translator: &Rc<TranslatorApp>, quitting: &AtomicBool) {
        let context = glib::MainContext::default();
        let shown = settle(&context, SETTLE_BOUND, || {
            toplevel_contains_text(copy::CLOSE_TITLE)
        });
        log.check(
            shown,
            "Ctrl+W on the main window presents the close dialog when the tray is active",
        );
        log.check(
            translator.widgets.window.is_visible(),
            "the main window stays visible while the close dialog asks",
        );
        log.check(
            !quitting.load(Ordering::SeqCst),
            "the Ctrl+W ask path does not mark the app quitting",
        );
        if let Some(button) = toplevel_button(copy::CLOSE_TITLE, copy::CLOSE_HIDE_LABEL) {
            button.emit_by_name::<()>("clicked", &[]);
        } else {
            log.check(false, "the Ctrl+W close dialog carries the hide button");
        }
        let hidden = settle(&context, SETTLE_BOUND, || {
            !translator.widgets.window.is_visible()
        });
        log.check(hidden, "choosing hide after Ctrl+W hides the main window");
        let gone = settle(&context, SETTLE_BOUND, || {
            !toplevel_contains_text(copy::CLOSE_TITLE)
        });
        log.check(gone, "the close dialog is dismissed after the choice");
    }

    fn inactive_tray_checks(
        log: &Rc<SmokeLog>,
        _translator: &Rc<TranslatorApp>,
        quitting: &AtomicBool,
    ) {
        let context = glib::MainContext::default();
        let quit = settle(&context, SETTLE_BOUND, || quitting.load(Ordering::SeqCst));
        log.check(
            quit,
            "Ctrl+W on the main window quits the app when the tray is inactive",
        );
        log.check(
            !toplevel_contains_text(copy::CLOSE_TITLE),
            "Ctrl+W with an inactive tray never asks",
        );
    }

    fn hide_behavior_checks(
        log: &Rc<SmokeLog>,
        translator: &Rc<TranslatorApp>,
        quitting: &AtomicBool,
    ) {
        let context = glib::MainContext::default();
        let hidden = settle(&context, SETTLE_BOUND, || {
            !translator.widgets.window.is_visible()
        });
        log.check(
            hidden,
            "Ctrl+W on the main window hides it when the applied behavior is hide",
        );
        log.check(
            !toplevel_contains_text(copy::CLOSE_TITLE),
            "Ctrl+W with the hide behavior never asks",
        );
        log.check(
            !quitting.load(Ordering::SeqCst),
            "the Ctrl+W hide path leaves the app running",
        );
    }

    fn quit_behavior_checks(
        log: &Rc<SmokeLog>,
        _translator: &Rc<TranslatorApp>,
        quitting: &AtomicBool,
    ) {
        let context = glib::MainContext::default();
        let quit = settle(&context, SETTLE_BOUND, || quitting.load(Ordering::SeqCst));
        log.check(
            quit,
            "Ctrl+W with an active tray and the quit behavior quits the app",
        );
        log.check(
            !toplevel_contains_text(copy::CLOSE_TITLE),
            "Ctrl+W with the quit behavior never asks",
        );
    }

    fn smoke_data_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        PathBuf::from(format!(
            "/tmp/translator-rn-gtkclose-{tag}-{}-{nanos}",
            std::process::id()
        ))
    }
}
