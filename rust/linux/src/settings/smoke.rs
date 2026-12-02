#[cfg(test)]
mod display_smoke {
    use std::cell::RefCell;
    use std::path::{Path, PathBuf};
    use std::rc::Rc;
    use std::sync::Arc;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use glib::timeout_add_local_once;
    use gtk::prelude::*;
    use opentranslate_core::deps::{PathDataDir, TokioSleeper};
    use opentranslate_core::settings::SettingsPlatform;
    use opentranslate_core::types::settings::SettingsPatch;
    use opentranslate_core::{
        Clock, Core, CoreDeps, CoreError, CoreEvents, ErrorParts, NoopCoreEvents, SecretsVault,
    };
    use serde_json::json;

    use crate::bridge::AsyncBridge;
    use crate::controller::TranslatorApp;
    use crate::deps::{SystemClock, UuidV4Source};
    use crate::model::notice::failure_toast;
    use crate::settings::SettingsWindow;

    const SMOKE_ENV: &str = "OPENTRANSLATE_SMOKE_DISPLAY";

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
            "/tmp/translator-rn-gtkset2-smoke-{}-{nanos}",
            std::process::id()
        ))
    }

    #[test]
    fn settings_window_builds_loads_and_hides_on_a_display() {
        if std::env::var(SMOKE_ENV).is_err() {
            return;
        }
        let data_dir = smoke_data_dir();
        let log = Rc::new(SmokeLog::default());
        let application = libadwaita::Application::new(
            Some("com.opentranslate.desktop.smoke.translator.rn.gtksettings"),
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
        check_failure_toast_builder(log);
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
        let seed = SettingsPatch {
            app: Some(json!({ "historyEnabled": false })),
            providers: None,
        };
        if core.settings_update(&seed).is_err() {
            log.check(false, "smoke settings file could not be seeded");
            app.quit();
            return;
        }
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
            .session
            .report_failure(&CoreError::Unknown(ErrorParts::app(
                "AppError",
                "smoke failure toast",
            )));
        build_and_destroy_filechooser_native(&settings.widgets.window);
        check_recorder_controller_floor(log, &settings);
        check_reset_dialog_floor(log, &settings.widgets.window);
        {
            let log = Rc::clone(log);
            let settings = Rc::clone(&settings);
            let tray = Arc::clone(&tray);
            let app = app.clone();
            timeout_add_local_once(Duration::from_millis(400), move || {
                log.check(
                    settings.widgets.window.is_visible(),
                    "settings window shown",
                );
                let loaded = settings.session.state.borrow().loaded;
                log.check(loaded, "settings load landed before the checks");
                check_recorder_roundtrip(&log, &settings);
                check_history_placeholder(&log, &core);
                check_tray_note(&log, &settings, &tray);
                settings.widgets.window.close();
                log.check(
                    !settings.widgets.window.is_visible(),
                    "settings window hidden after close",
                );
                app.quit();
            });
        }
    }

    fn check_history_placeholder(log: &Rc<SmokeLog>, core: &Arc<Core>) {
        let kept_off = core
            .settings_get()
            .is_ok_and(|snapshot| !snapshot.app.history_enabled);
        log.check(
            kept_off,
            "rendering saved a placeholder over the seeded history setting",
        );
    }

    fn check_tray_note(
        log: &Rc<SmokeLog>,
        settings: &Rc<SettingsWindow>,
        tray: &Arc<crate::tray::TrayState>,
    ) {
        log.check(
            settings.widgets.general.tray_note_label.is_visible(),
            "the notes-group tray note shows with showTray on and no host",
        );
        tray.set_registered(true);
        settings.render();
        log.check(
            !settings.widgets.general.tray_note_label.is_visible(),
            "the notes-group tray note hides once a host registers",
        );
    }

    fn check_failure_toast_builder(log: &Rc<SmokeLog>) {
        let toast = failure_toast("smoke failure message");
        log.check(
            toast.title().as_deref() == Some("smoke failure message"),
            "failure toast carries the message as its title",
        );
        log.check(
            toast.find_property("description").is_none(),
            "adw toast exposes no description property",
        );
    }

    fn build_and_destroy_filechooser_native(parent: &libadwaita::PreferencesWindow) {
        let filter = gtk::FileFilter::new();
        filter.add_pattern("*.json");
        filter.add_mime_type("application/json");
        let native = gtk::FileChooserNative::new(
            None,
            Some(parent),
            gtk::FileChooserAction::Open,
            None,
            None,
        );
        native.set_modal(true);
        native.add_filter(&filter);
        native.destroy();
    }

    fn check_recorder_roundtrip(log: &Rc<SmokeLog>, settings: &SettingsWindow) {
        log.check(
            settings.recorder.borrow().button_text() == "Ctrl+C+C",
            "recorder shows the platform-formatted default",
        );
        settings.recorder.borrow_mut().toggle();
        settings.render();
        log.check(
            settings.recorder_controller.borrow().is_some(),
            "recording attaches the key controller",
        );
        settings.recorder.borrow_mut().cancel();
        settings.render();
        log.check(
            settings.recorder_controller.borrow().is_none(),
            "cancelling removes the key controller",
        );
    }

    fn check_recorder_controller_floor(log: &Rc<SmokeLog>, settings: &SettingsWindow) {
        let controller = gtk::EventControllerKey::new();
        controller.set_propagation_phase(gtk::PropagationPhase::Capture);
        settings.widgets.window.add_controller(controller.clone());
        settings.widgets.window.remove_controller(&controller);
        log.check(
            settings
                .widgets
                .shortcuts
                .recorder_button
                .is::<gtk::Button>(),
            "recorder control builds",
        );
    }

    fn check_reset_dialog_floor(log: &Rc<SmokeLog>, parent: &libadwaita::PreferencesWindow) {
        let (dialog, cancel) = crate::settings::pages::build_reset_dialog(parent);
        cancel.set_sensitive(false);
        dialog.connect_close_request(|_dialog| glib::Propagation::Stop);
        log.check(
            dialog.secondary_text().as_deref() == Some(crate::settings::copy::RESET_DIALOG_BODY),
            "reset dialog carries the body text",
        );
        dialog.destroy();
    }
}
