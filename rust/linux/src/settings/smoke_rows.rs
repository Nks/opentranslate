#[cfg(test)]
mod rows_dialogs_smoke {
    use std::cell::RefCell;
    use std::path::{Path, PathBuf};
    use std::rc::Rc;
    use std::sync::Arc;
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    use glib::timeout_add_local_once;
    use gtk::prelude::*;
    use opentranslate_core::deps::{PathDataDir, TokioSleeper};
    use opentranslate_core::settings::SettingsPlatform;
    use opentranslate_core::{Clock, Core, CoreDeps, CoreEvents, NoopCoreEvents, SecretsVault};

    use crate::atspi_reader::{NamesOutcome, NamesProbe};
    use crate::bridge::AsyncBridge;
    use crate::close::{CloseActions, GtkCloseActions};
    use crate::controller::TranslatorApp;
    use crate::copy as root_copy;
    use crate::deps::{SystemClock, UuidV4Source};
    use crate::settings::SettingsWindow;
    use crate::settings::copy;
    use crate::smoke_bus;

    const SMOKE_ENV: &str = "OPENTRANSLATE_SMOKE_DISPLAY";
    const SMOKE_APP_NAME: &str = "opentranslate-linux-smoke-rows";
    const WALK_BOUND: Duration = Duration::from_secs(8);
    const GIVE_UP_BOUND: Duration = Duration::from_secs(45);
    const EXPECTED_NODES: [(&str, &str); 4] = [
        ("combo box", copy::RETENTION_ACCESSIBLE),
        ("combo box", copy::THEME_LABEL),
        ("dialog", copy::RESET_DIALOG_TITLE),
        ("dialog", root_copy::CLOSE_TITLE),
    ];

    #[derive(Default)]
    struct SmokeLog {
        problems: RefCell<Vec<String>>,
    }

    impl SmokeLog {
        fn check(&self, condition: bool, what: &str) {
            if !condition {
                self.problems.borrow_mut().push(what.to_owned());
            }
        }
    }

    fn smoke_data_dir() -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        PathBuf::from(format!(
            "/tmp/translator-rn-gtkfind3-rows-smoke-{}-{nanos}",
            std::process::id()
        ))
    }

    #[test]
    fn rows_and_dialogs_expose_their_app_names_over_atspi() {
        if std::env::var(SMOKE_ENV).is_err() {
            return;
        }
        match smoke_bus::private_session_bus() {
            Ok(bus) => {
                eprintln!("rows smoke runs on the private session bus {bus} the harness created");
            }
            Err(reason) => {
                eprintln!("rows smoke refuses to run: {reason}");
                return;
            }
        }
        let data_dir = smoke_data_dir();
        let log = Rc::new(SmokeLog::default());
        let application = libadwaita::Application::new(
            Some("com.opentranslate.desktop.smoke.translator.rn.gtkfind3rows"),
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
        let problems = log.problems.take();
        let _ignored = std::fs::remove_dir_all(&data_dir);
        assert!(problems.is_empty(), "rows smoke problems: {problems:?}");
    }

    fn build_core(log: &Rc<SmokeLog>, data_dir: &Path) -> Option<Arc<Core>> {
        if libadwaita::init().is_err() {
            log.check(false, "libadwaita init failed");
            return None;
        }
        if std::fs::create_dir_all(data_dir).is_err() {
            log.check(false, "smoke temp dir could not be created");
            return None;
        }
        let clock: Arc<dyn Clock> = Arc::new(SystemClock);
        let vault = SecretsVault::in_memory(data_dir, Arc::clone(&clock), None);
        let events: Arc<dyn CoreEvents> = Arc::new(NoopCoreEvents);
        match Core::new(CoreDeps {
            clock,
            ids: Arc::new(UuidV4Source::default()),
            data_dir: Arc::new(PathDataDir::new(data_dir)),
            vault,
            platform: SettingsPlatform::Linux,
            events,
            sleeper: Arc::new(TokioSleeper),
        }) {
            Ok(core) => Some(Arc::new(core)),
            Err(error) => {
                log.check(
                    false,
                    &format!("smoke core build failed: {}", error.category_id()),
                );
                None
            }
        }
    }

    fn run_steps(app: &libadwaita::Application, log: &Rc<SmokeLog>, data_dir: &Path) {
        let Some(core) = build_core(log, data_dir) else {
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
        let settings = SettingsWindow::new(
            Arc::clone(&core),
            Rc::clone(&bridge),
            Rc::clone(&translator),
            None,
            Arc::clone(&tray),
            Arc::new(std::sync::atomic::AtomicBool::new(false)),
        );
        settings.wire_signals();
        settings.show();
        settings
            .widgets
            .advanced
            .reset_button
            .emit_by_name::<()>("clicked", &[]);
        let close_actions = GtkCloseActions::new(
            Rc::clone(&translator),
            app.clone(),
            Arc::clone(&core),
            Rc::clone(&bridge),
        );
        close_actions.present_choices(Box::new(|_choice, _remember| {}));
        let probe = Rc::new(RefCell::new(NamesProbe::start(
            SMOKE_APP_NAME.to_owned(),
            copy::SETTINGS_TITLE.to_owned(),
            WALK_BOUND,
        )));
        let state = Rc::new(RefCell::new((Instant::now(), Vec::new())));
        let app_deadline = app.clone();
        let probe_deadline = Rc::clone(&probe);
        let state_deadline = Rc::clone(&state);
        let log_deadline = Rc::clone(log);
        timeout_add_local_once(GIVE_UP_BOUND, move || {
            finish(&log_deadline, &state_deadline.borrow().1, true);
            probe_deadline.borrow_mut().stop();
            app_deadline.quit();
        });
        {
            let log = Rc::clone(log);
            let app = app.clone();
            let probe = Rc::clone(&probe);
            let state = Rc::clone(&state);
            glib::timeout_add_local(Duration::from_millis(200), move || {
                let outcome = probe.borrow().poll();
                let Some(outcome) = outcome else {
                    return glib::ControlFlow::Continue;
                };
                match outcome {
                    NamesOutcome::Nodes(nodes) => {
                        if missing_nodes(&nodes).is_empty() {
                            finish(&log, &nodes, false);
                            probe.borrow_mut().stop();
                            app.quit();
                            return glib::ControlFlow::Break;
                        }
                        let started_at = state.borrow().0;
                        if started_at.elapsed() >= Duration::from_secs(15) {
                            finish(&log, &nodes, true);
                            probe.borrow_mut().stop();
                            app.quit();
                            return glib::ControlFlow::Break;
                        }
                        *state.borrow_mut() = (started_at, nodes);
                        probe.borrow_mut().stop();
                        *probe.borrow_mut() = NamesProbe::start(
                            SMOKE_APP_NAME.to_owned(),
                            copy::SETTINGS_TITLE.to_owned(),
                            WALK_BOUND,
                        );
                    }
                    NamesOutcome::Failed(reason) => {
                        log.check(false, &format!("atspi probe failed: {reason}"));
                        probe.borrow_mut().stop();
                        *probe.borrow_mut() = NamesProbe::start(
                            SMOKE_APP_NAME.to_owned(),
                            copy::SETTINGS_TITLE.to_owned(),
                            WALK_BOUND,
                        );
                    }
                }
                glib::ControlFlow::Continue
            });
        }
    }

    fn missing_nodes(nodes: &[(String, String)]) -> Vec<String> {
        let mut missing = Vec::new();
        for (role, name) in EXPECTED_NODES {
            let found = nodes
                .iter()
                .any(|(node_role, node_name)| node_role == role && node_name == name);
            if !found {
                missing.push(format!("{role} named {name:?}"));
            }
        }
        missing
    }

    fn finish(log: &SmokeLog, nodes: &[(String, String)], timed_out: bool) {
        if timed_out {
            eprintln!("rows smoke final node dump: {nodes:?}");
        }
        for problem in missing_nodes(nodes) {
            log.check(false, &format!("no {problem} over AT-SPI"));
        }
        let titled = nodes
            .iter()
            .any(|(role, name)| role == "combo box" && name == copy::RETENTION_LABEL);
        log.check(
            !titled,
            "a combo box still reports the visible row title as its name",
        );
    }
}
