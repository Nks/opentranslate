#[cfg(test)]
mod a11y_names_smoke {
    use std::cell::RefCell;
    use std::path::{Path, PathBuf};
    use std::rc::Rc;
    use std::sync::Arc;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use glib::timeout_add_local_once;
    use gtk::prelude::*;
    use libadwaita::prelude::*;
    use opentranslate_core::deps::{PathDataDir, TokioSleeper};
    use opentranslate_core::settings::SettingsPlatform;
    use opentranslate_core::{Clock, Core, CoreDeps, CoreEvents, NoopCoreEvents, SecretsVault};

    use crate::atspi_reader::{NamesOutcome, NamesProbe};
    use crate::bridge::AsyncBridge;
    use crate::controller::TranslatorApp;
    use crate::deps::{SystemClock, UuidV4Source};
    use crate::settings::SettingsWindow;
    use crate::settings::copy;
    use crate::smoke_bus;

    const SMOKE_ENV: &str = "OPENTRANSLATE_SMOKE_DISPLAY";
    const SMOKE_APP_NAME: &str = "opentranslate-linux-smoke-names";
    const EXPECTED_BUTTONS: [&str; 2] = [
        "Test Google Cloud Translation connection",
        "Test LibreTranslate connection",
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
            "/tmp/translator-rn-gtkfind2-names-smoke-{}-{nanos}",
            std::process::id()
        ))
    }

    #[test]
    fn provider_test_button_names_are_visible_over_atspi() {
        if std::env::var(SMOKE_ENV).is_err() {
            return;
        }
        match smoke_bus::private_session_bus() {
            Ok(bus) => {
                eprintln!("names smoke runs on the private session bus {bus} the harness created");
            }
            Err(reason) => {
                eprintln!("names smoke refuses to run: {reason}");
                return;
            }
        }
        let data_dir = smoke_data_dir();
        let log = Rc::new(SmokeLog::default());
        let application = libadwaita::Application::new(
            Some("com.opentranslate.desktop.smoke.translator.rn.gtknames"),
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
        assert!(problems.is_empty(), "names smoke problems: {problems:?}");
    }

    fn run_steps(app: &libadwaita::Application, log: &Rc<SmokeLog>, data_dir: &Path) {
        if libadwaita::init().is_err() {
            log.check(false, "libadwaita init failed");
            app.quit();
            return;
        }
        if std::fs::create_dir_all(data_dir).is_err() {
            log.check(false, "smoke temp dir could not be created");
            app.quit();
            return;
        }
        let clock: Arc<dyn Clock> = Arc::new(SystemClock);
        let vault = SecretsVault::in_memory(data_dir, Arc::clone(&clock), None);
        let events: Arc<dyn CoreEvents> = Arc::new(NoopCoreEvents);
        let core = match Core::new(CoreDeps {
            clock,
            ids: Arc::new(UuidV4Source::default()),
            data_dir: Arc::new(PathDataDir::new(data_dir)),
            vault,
            platform: SettingsPlatform::Linux,
            events,
            sleeper: Arc::new(TokioSleeper),
        }) {
            Ok(core) => Arc::new(core),
            Err(error) => {
                log.check(
                    false,
                    &format!("smoke core build failed: {}", error.category_id()),
                );
                app.quit();
                return;
            }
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
            translator,
            None,
            Arc::clone(&tray),
            Arc::new(std::sync::atomic::AtomicBool::new(false)),
        );
        settings.wire_signals();
        settings.show();
        settings
            .widgets
            .window
            .set_visible_page(&settings.widgets.providers_page);
        let probe = Rc::new(std::cell::RefCell::new(NamesProbe::start(
            SMOKE_APP_NAME.to_owned(),
            copy::SETTINGS_TITLE.to_owned(),
            Duration::from_secs(45),
        )));
        let app_deadline = app.clone();
        let probe_deadline = Rc::clone(&probe);
        timeout_add_local_once(Duration::from_secs(70), move || {
            probe_deadline.borrow_mut().stop();
            app_deadline.quit();
        });
        {
            let log = Rc::clone(log);
            let app = app.clone();
            let probe = Rc::clone(&probe);
            glib::timeout_add_local(Duration::from_millis(200), move || {
                let outcome = probe.borrow().poll();
                let Some(outcome) = outcome else {
                    return glib::ControlFlow::Continue;
                };
                match outcome {
                    NamesOutcome::Nodes(nodes) => check_names(&log, &nodes),
                    NamesOutcome::Failed(reason) => {
                        log.check(false, &format!("atspi probe failed: {reason}"));
                    }
                }
                probe.borrow_mut().stop();
                app.quit();
                glib::ControlFlow::Break
            });
        }
    }

    fn check_names(log: &SmokeLog, nodes: &[(String, String)]) {
        for expected in EXPECTED_BUTTONS {
            let found = nodes
                .iter()
                .any(|(role, name)| role == "push button" && name == expected);
            log.check(
                found,
                &format!("no push button named {expected:?} over AT-SPI"),
            );
        }
        let visible_as_name = nodes
            .iter()
            .any(|(role, name)| role == "push button" && name == "Test Connection");
        log.check(
            !visible_as_name,
            "a push button still reports the visible label as its name",
        );
    }
}
