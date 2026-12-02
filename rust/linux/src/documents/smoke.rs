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
    use opentranslate_core::{Clock, Core, CoreDeps, CoreEvents, NoopCoreEvents, SecretsVault};

    use crate::bridge::AsyncBridge;
    use crate::controller::TranslatorApp;
    use crate::deps::{SystemClock, UuidV4Source};
    use crate::documents::state::text_error;
    use crate::documents::{DocumentsWindow, GioFolderRevealer};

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

    fn smoke_data_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        PathBuf::from(format!(
            "/tmp/translator-rn-gtkhistdocs-smoke-{tag}-{}-{nanos}",
            std::process::id()
        ))
    }

    #[test]
    fn documents_window_builds_shows_and_hides_on_a_display() {
        if std::env::var(SMOKE_ENV).is_err() {
            return;
        }
        let data_dir = smoke_data_dir("documents");
        let log = Rc::new(SmokeLog::default());
        let application = libadwaita::Application::new(
            Some("com.opentranslate.desktop.smoke.translator.rn.gtkhistdocs.documents"),
            gtk::gio::ApplicationFlags::NON_UNIQUE,
        );
        {
            let log = Rc::clone(&log);
            let data_dir = data_dir.clone();
            application.connect_activate(move |app| {
                run_steps(app, &log, &data_dir);
            });
        }
        let _ignored = application.run();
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
        let translator = TranslatorApp::new(Arc::clone(&core), Rc::clone(&bridge), app);
        translator.boot();
        let window = DocumentsWindow::new(
            Arc::clone(&core),
            Rc::clone(&bridge),
            app,
            Rc::clone(&translator),
            Rc::new(GioFolderRevealer),
            Rc::new(|| {}),
        );
        window.wire_signals();
        window.show_window();
        build_and_destroy_filechooser_native(&window);
        {
            let log = Rc::clone(log);
            let window = Rc::clone(&window);
            let app = app.clone();
            timeout_add_local_once(Duration::from_millis(600), move || {
                log.check(
                    window.widgets.empty_page.is_visible(),
                    "empty provider state replaces the workspace",
                );
                log.check(
                    !window.widgets.workspace.is_visible(),
                    "workspace hidden without a configured provider",
                );
                window.session.state.borrow_mut().error = Some(text_error("smoke alert"));
                window.render();
                log.check(
                    window.widgets.error.root.is_visible(),
                    "alert box renders through builder markup",
                );
                let role = window
                    .widgets
                    .capability
                    .group
                    .property::<gtk::AccessibleRole>("accessible-role");
                log.check(
                    role == gtk::AccessibleRole::Status,
                    "capability group announces changes with the status role",
                );
                window.widgets.window.close();
                log.check(
                    !window.widgets.window.is_visible(),
                    "documents window hidden after close",
                );
                app.quit();
            });
        }
    }

    fn build_and_destroy_filechooser_native(window: &DocumentsWindow) {
        let formats = vec![".txt".to_owned()];
        let native = gtk::FileChooserNative::new(
            None,
            Some(&window.widgets.window),
            gtk::FileChooserAction::Open,
            None,
            None,
        );
        native.set_modal(true);
        crate::documents::controller::attach_pick_filters(&native, &formats);
        native.destroy();
    }
}
