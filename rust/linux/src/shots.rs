use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use glib::timeout_add_local_once;
use gtk::prelude::*;
use libadwaita::prelude::*;
use opentranslate_core::deps::{PathDataDir, TokioSleeper};
use opentranslate_core::settings::SettingsPlatform;
use opentranslate_core::{Clock, Core, CoreDeps, CoreEvents, NoopCoreEvents, SecretsVault};

use crate::bridge::AsyncBridge;
use crate::capture::capture_window;
use crate::controller::TranslatorApp;
use crate::deps::{SystemClock, UuidV4Source};
use crate::documents::DocumentsWindow;
use crate::history::{CoreHistoryPort, HistoryWindow};
use crate::settings::SettingsWindow;
use crate::shotdata::{
    probe_icons, seed_documents, seed_history, seed_main_state, seed_settings, temp_data_dir,
};

const SHOTS_ENV: &str = "OPENTRANSLATE_SHOTS_DIR";

#[derive(Default)]
struct ShotLog {
    problems: RefCell<Vec<String>>,
    written: RefCell<Vec<String>>,
}

impl ShotLog {
    fn check(&self, condition: bool, what: &str) {
        if !condition {
            self.problems.borrow_mut().push(what.to_owned());
        }
    }

    fn capture(&self, window: &impl IsA<gtk::Window>, dir: &Path, name: &str) {
        match capture_window(window, &dir.join(name)) {
            Ok(()) => {
                self.written.borrow_mut().push(name.to_owned());
                eprintln!("wrote {}", dir.join(name).display());
            }
            Err(error) => self.check(false, &format!("{name}: {error}")),
        }
    }
}

#[test]
#[ignore = "renders every window and settings page and writes PNGs; run it explicitly under Xvfb"]
fn captures_every_window() {
    let Some(dir) = std::env::var_os(SHOTS_ENV).map(PathBuf::from) else {
        return;
    };
    let data_dir = temp_data_dir();
    let log = Rc::new(ShotLog::default());
    let application = libadwaita::Application::new(
        Some("com.opentranslate.desktop.shots.translator.rn.gtkpolish"),
        gtk::gio::ApplicationFlags::NON_UNIQUE,
    );
    {
        let log = Rc::clone(&log);
        let data_dir = data_dir.clone();
        application.connect_activate(move |app| {
            run(app, &log, &dir, &data_dir);
        });
    }
    let _ignored = application.run_with_args(&["translator-rn-gtkpolish-shots"]);
    let problems = log.problems.take();
    let written = log.written.take();
    let _ignored = std::fs::remove_dir_all(&data_dir);
    assert!(problems.is_empty(), "shot problems: {problems:?}");
    assert_eq!(written.len(), 8, "expected eight PNGs, wrote {written:?}");
}

fn run(app: &libadwaita::Application, log: &Rc<ShotLog>, dir: &Path, data_dir: &Path) {
    if libadwaita::init().is_err() {
        log.check(false, "libadwaita init failed");
        app.quit();
        return;
    }
    log.check(
        std::fs::create_dir_all(data_dir).is_ok(),
        "shots data dir could not be created",
    );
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
                &format!("shots core build failed: {}", error.category_id()),
            );
            app.quit();
            return;
        }
    };
    log.check(seed_history(&core), "history rows seeded");
    log.check(seed_settings(&core), "settings seeded");
    let bridge = match AsyncBridge::new(&glib::MainContext::default()) {
        Ok(bridge) => Rc::new(bridge),
        Err(message) => {
            log.check(false, &format!("shots async bridge failed: {message}"));
            app.quit();
            return;
        }
    };
    probe_icons();
    let translator = TranslatorApp::new(Arc::clone(&core), Rc::clone(&bridge), app);
    seed_main_state(&translator);
    translator.widgets.window.present();
    let port: Rc<dyn crate::history::HistoryPort> =
        Rc::new(CoreHistoryPort::new(Arc::clone(&core), Rc::clone(&bridge)));
    let history = HistoryWindow::new(app, port, Rc::new(|_entry| {}), Rc::new(|| {}));
    history.wire_signals();
    history.show_window();
    let documents = DocumentsWindow::new(
        Arc::clone(&core),
        Rc::clone(&bridge),
        app,
        Rc::clone(&translator),
        Rc::new(crate::documents::GioFolderRevealer),
        Rc::new(|| {}),
    );
    documents.wire_signals();
    seed_documents(&documents);
    documents.widgets.window.present();
    let translator_for_shots = Rc::clone(&translator);
    let settings = SettingsWindow::new(
        Arc::clone(&core),
        Rc::clone(&bridge),
        translator,
        None,
        Arc::new(crate::tray::TrayState::new()),
        Arc::new(std::sync::atomic::AtomicBool::new(false)),
    );
    settings.wire_signals();
    settings.show();
    {
        let log = Rc::clone(log);
        let dir = dir.to_path_buf();
        let app = app.clone();
        let history = Rc::clone(&history);
        let documents = Rc::clone(&documents);
        let translator = translator_for_shots;
        timeout_add_local_once(Duration::from_millis(900), move || {
            log.capture(&translator.widgets.window, &dir, "main.png");
            log.capture(&history.widgets.window, &dir, "history.png");
            log.capture(&documents.widgets.window, &dir, "documents.png");
            settings_pages_step(log, settings, dir, app);
        });
    }
}

fn settings_pages_step(
    log: Rc<ShotLog>,
    settings: Rc<SettingsWindow>,
    dir: PathBuf,
    app: libadwaita::Application,
) {
    let steps = vec![
        ("settings-general.png", None),
        (
            "settings-providers.png",
            Some(settings.widgets.providers_page.clone()),
        ),
        (
            "settings-shortcuts.png",
            Some(settings.widgets.shortcuts.page.clone()),
        ),
        (
            "settings-advanced.png",
            Some(settings.widgets.advanced.page.clone()),
        ),
        (
            "settings-about.png",
            Some(settings.widgets.about_page.clone()),
        ),
    ];
    step_capture(log, settings, dir, app, &steps);
}

fn step_capture(
    log: Rc<ShotLog>,
    settings: Rc<SettingsWindow>,
    dir: PathBuf,
    app: libadwaita::Application,
    steps: &[(&'static str, Option<libadwaita::PreferencesPage>)],
) {
    let Some((name, page)) = steps.first().cloned() else {
        app.quit();
        return;
    };
    if let Some(page) = page {
        settings.widgets.window.set_visible_page(&page);
    }
    let remaining = steps[1..].to_vec();
    timeout_add_local_once(Duration::from_millis(300), move || {
        log.capture(&settings.widgets.window, &dir, name);
        step_capture(log, settings, dir, app, &remaining);
    });
}
