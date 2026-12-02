#[cfg(test)]
mod display_smoke {
    use std::path::Path;
    use std::rc::Rc;
    use std::time::Duration;

    use glib::timeout_add_local_once;
    use gtk::prelude::*;

    use crate::documents::state::text_error;
    use crate::documents::{DocumentsWindow, GioFolderRevealer};
    use crate::settings::smoke_endpoint::build_session;
    use crate::smoke_bus;
    use crate::smoke_support::{SmokeLog, settle, smoke_data_dir};

    const SMOKE_ENV: &str = "OPENTRANSLATE_SMOKE_DISPLAY";
    const SMOKE_APP_NAME: &str = "opentranslate-linux-smoke-documents";
    const STEP_BOUND: Duration = Duration::from_secs(20);
    const GIVE_UP_BOUND: Duration = Duration::from_secs(60);

    #[test]
    fn documents_window_builds_shows_and_hides_on_a_display() {
        if std::env::var(SMOKE_ENV).is_err() {
            return;
        }
        match smoke_bus::private_session_bus() {
            Ok(bus) => {
                eprintln!("documents smoke runs on the private session bus {bus}");
            }
            Err(reason) => {
                eprintln!("documents smoke refuses to run: {reason}");
                return;
            }
        }
        let data_dir = smoke_data_dir("documents");
        let log = Rc::new(SmokeLog::default());
        let application = libadwaita::Application::new(
            Some("com.opentranslate.desktop.smoke.documents"),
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
        assert!(problems.is_empty(), "smoke problems: {problems:?}");
    }

    fn run_steps(app: &libadwaita::Application, log: &Rc<SmokeLog>, data_dir: &Path) {
        let Some((_endpoint, core, translator, bridge)) = build_session(log, data_dir, app) else {
            app.quit();
            return;
        };
        let app_deadline = app.clone();
        timeout_add_local_once(GIVE_UP_BOUND, move || {
            app_deadline.quit();
        });
        let context = glib::MainContext::default();
        let configured = settle(&context, STEP_BOUND, || {
            translator.state.borrow().has_configured_provider()
        });
        if !configured {
            log.check(
                false,
                "the seeded provider never reached the main window state",
            );
            app.quit();
            return;
        }
        let window = DocumentsWindow::new(
            core,
            bridge,
            app,
            Rc::clone(&translator),
            Rc::new(GioFolderRevealer),
            Rc::new(|| {}),
        );
        window.wire_signals();
        window.show_window();
        let workspace = settle(&context, STEP_BOUND, || {
            window.widgets.workspace.is_visible() && !window.widgets.empty_page.is_visible()
        });
        log.check(
            workspace,
            "a configured provider replaces the empty state with the workspace",
        );
        build_and_destroy_filechooser_native(&window);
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
