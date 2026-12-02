#[cfg(test)]
mod display_smoke {
    use std::cell::RefCell;
    use std::path::{Path, PathBuf};
    use std::rc::Rc;
    use std::sync::Arc;
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    use gtk::prelude::*;

    use opentranslate_core::deps::{PathDataDir, TokioSleeper};
    use opentranslate_core::settings::SettingsPlatform;
    use opentranslate_core::{Clock, Core, CoreDeps, CoreEvents, NoopCoreEvents, SecretsVault};

    use crate::bridge::AsyncBridge;
    use crate::controller::TranslatorApp;
    use crate::deps::{SystemClock, UuidV4Source};

    const SMOKE_ENV: &str = "OPENTRANSLATE_SMOKE_DISPLAY";
    const FIRED_DEADLINE: Duration = Duration::from_secs(5);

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
            "/tmp/translator-rn-gtkdebounce-smoke-{}-{nanos}",
            std::process::id()
        ))
    }

    #[test]
    fn a_fired_translate_debounce_leaves_no_id_for_the_next_schedule_or_cancel() {
        if std::env::var(SMOKE_ENV).is_err() {
            return;
        }
        let data_dir = smoke_data_dir();
        let log = Rc::new(SmokeLog::default());
        let application = libadwaita::Application::new(
            Some("com.opentranslate.desktop.smoke.translator.rn.gtkdebounce"),
            gtk::gio::ApplicationFlags::NON_UNIQUE,
        );
        {
            let log = Rc::clone(&log);
            let data_dir = data_dir.clone();
            application.connect_activate(move |app| {
                run_steps(app, &log, &data_dir);
            });
        }
        let _ignored = application.run_with_args(&["opentranslate-linux-smoke"]);
        let problems = log.problems.take();
        let _ignored = std::fs::remove_dir_all(&data_dir);
        assert!(problems.is_empty(), "smoke problems: {problems:?}");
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
        let translator = TranslatorApp::new(core, Rc::clone(&bridge), app);
        {
            let mut state = translator.state.borrow_mut();
            state.active_provider_id = Some("libretranslate".to_owned());
            state.source_text = "Hello".to_owned();
        }
        run_rounds(log, &translator);
        app.quit();
    }

    fn run_rounds(log: &Rc<SmokeLog>, translator: &Rc<TranslatorApp>) {
        let context = glib::MainContext::default();
        translator.schedule_translate();
        let fired_once = wait_for_translate_to_settle(translator, &context);
        log.check(fired_once, "first debounce fired and settled");
        if !fired_once {
            return;
        }
        clear_translate_failure(translator);
        translator.schedule_translate();
        let fired_twice = wait_for_translate_to_settle(translator, &context);
        log.check(fired_twice, "second debounce refired after the first fired");
        clear_translate_failure(translator);
        translator.schedule_translate();
        translator.cancel_debounce();
        log.check(
            translator.state.borrow().status_error.is_none(),
            "cancel leaves no stale debounce id to remove",
        );
    }

    fn wait_for_translate_to_settle(
        translator: &TranslatorApp,
        context: &glib::MainContext,
    ) -> bool {
        let deadline = Instant::now() + FIRED_DEADLINE;
        let mut settled = false;
        while !settled && Instant::now() < deadline {
            context.iteration(true);
            settled = {
                let state = translator.state.borrow();
                !state.translate_loading && state.status_error.is_some()
            };
        }
        settled
    }

    fn clear_translate_failure(translator: &TranslatorApp) {
        let mut state = translator.state.borrow_mut();
        state.status_error = None;
        state.status_detail = None;
    }
}
