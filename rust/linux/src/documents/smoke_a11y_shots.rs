#[cfg(test)]
mod documents_a11y_shots {
    use std::path::{Path, PathBuf};
    use std::rc::Rc;
    use std::sync::Arc;
    use std::time::Duration;

    use glib::timeout_add_local_once;
    use gtk::prelude::*;
    use opentranslate_core::types::documents::DocumentStatus;

    use crate::capture::capture_window;
    use crate::documents::copy as docs_copy;
    use crate::documents::{DocumentsWindow, GioFolderRevealer};
    use crate::settings::smoke_endpoint::build_session;
    use crate::smoke_bus;
    use crate::smoke_support::{SmokeLog, pump_for, settle, smoke_data_dir};

    const SMOKE_ENV: &str = "OPENTRANSLATE_SMOKE_DISPLAY";
    const SHOTS_ENV: &str = "OPENTRANSLATE_SHOTS_DIR";
    const SMOKE_APP_NAME: &str = "translator-rn-gtkfind6-docs-a11y-shots";
    const STEP_BOUND: Duration = Duration::from_secs(20);
    const FIRST_PUMP: Duration = Duration::from_millis(900);
    const SECOND_PUMP: Duration = Duration::from_millis(400);
    const SUPPORTED_FORMATS: [&str; 2] = [".txt", ".pdf"];

    #[test]
    #[ignore = "renders the documents window in both capability states and writes two PNGs; run it explicitly under Xvfb"]
    fn captures_documents_capability_states() {
        let Some(dir) = std::env::var_os(SHOTS_ENV).map(PathBuf::from) else {
            return;
        };
        if std::env::var(SMOKE_ENV).is_err() {
            return;
        }
        match smoke_bus::private_session_bus() {
            Ok(bus) => {
                eprintln!("documents capability shots run on the private session bus {bus}");
            }
            Err(reason) => {
                eprintln!("documents capability shots refuse to run: {reason}");
                return;
            }
        }
        let data_dir = smoke_data_dir("docs-a11y-shots");
        let log = Rc::new(SmokeLog::default());
        let application = libadwaita::Application::new(
            Some("com.opentranslate.desktop.smoke.translator.rn.gtkfind6docsshots"),
            gtk::gio::ApplicationFlags::NON_UNIQUE,
        );
        {
            let log = Rc::clone(&log);
            let data_dir = data_dir.clone();
            application.connect_activate(move |app| {
                run_steps(app, &log, &data_dir, &dir);
            });
        }
        let _ignored = application.run_with_args(&[SMOKE_APP_NAME]);
        let problems = log.problems();
        let _ignored = std::fs::remove_dir_all(&data_dir);
        assert!(
            problems.is_empty(),
            "documents capability shots problems: {problems:?}"
        );
    }

    fn run_steps(
        app: &libadwaita::Application,
        log: &Rc<SmokeLog>,
        data_dir: &Path,
        shots_dir: &Path,
    ) {
        let Some((endpoint, core, translator, bridge)) = build_session(log, data_dir, app) else {
            app.quit();
            return;
        };
        let app_deadline = app.clone();
        let log_deadline = Rc::clone(log);
        timeout_add_local_once(Duration::from_secs(60), move || {
            log_deadline.check(false, "the documents capability shots never finished");
            app_deadline.quit();
        });
        let documents = DocumentsWindow::new(
            Arc::clone(&core),
            bridge,
            app,
            Rc::clone(&translator),
            Rc::new(GioFolderRevealer),
            Rc::new(|| {}),
        );
        documents.wire_signals();
        let context = glib::MainContext::default();
        let ready = settle(&context, STEP_BOUND, || {
            translator.state.borrow().has_configured_provider()
        });
        if !ready {
            log.check(false, "the seeded provider never reached the app state");
            drop(endpoint);
            app.quit();
            return;
        }
        {
            let mut docs = documents.session.state.borrow_mut();
            docs.checking = false;
            docs.status = Some(DocumentStatus {
                supported: true,
                formats: SUPPORTED_FORMATS
                    .iter()
                    .map(|format| (*format).to_owned())
                    .collect(),
                message: docs_copy::CAPABILITY_AVAILABLE_FALLBACK.to_owned(),
            });
        }
        documents.render();
        documents.widgets.window.present();
        pump_for(&context, FIRST_PUMP);
        capture_state(log, &documents, shots_dir, "documents-available.png");
        {
            let mut docs = documents.session.state.borrow_mut();
            docs.status = Some(DocumentStatus {
                supported: false,
                formats: Vec::new(),
                message: docs_copy::CAPABILITY_UNSUPPORTED_FALLBACK.to_owned(),
            });
        }
        documents.render();
        pump_for(&context, SECOND_PUMP);
        capture_state(log, &documents, shots_dir, "documents-unavailable.png");
        drop(endpoint);
        app.quit();
    }

    fn capture_state(log: &Rc<SmokeLog>, documents: &DocumentsWindow, dir: &Path, name: &str) {
        match capture_window(&documents.widgets.window, &dir.join(name)) {
            Ok(()) => eprintln!("wrote {}", dir.join(name).display()),
            Err(error) => log.check(false, &format!("{name}: {error}")),
        }
    }
}
