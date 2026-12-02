#[cfg(test)]
mod documents_a11y_smoke {
    use std::path::Path;
    use std::rc::Rc;
    use std::sync::Arc;
    use std::time::Duration;

    use gtk::prelude::*;
    use opentranslate_core::FormattedError;
    use opentranslate_core::types::documents::{DocumentPickResponse, DocumentStatus};

    use crate::atspi_visible::{VisibleNode, check_absent, walk_visible_nodes};
    use crate::copy as root_copy;
    use crate::documents::copy as docs_copy;
    use crate::documents::smoke_a11y_nodes::{
        DETAIL_TEXT, SHORT_TEXT, SUPPORTED_FORMATS, check_available, check_capability_named,
        check_selected_document,
    };
    use crate::documents::{DocumentsWindow, GioFolderRevealer};
    use crate::settings::smoke_endpoint::build_session;
    use crate::smoke_bus;
    use crate::smoke_support::{SmokeLog, pump_for, settle, smoke_data_dir};

    const SMOKE_ENV: &str = "OPENTRANSLATE_SMOKE_DISPLAY";
    const SMOKE_APP_NAME: &str = "translator-rn-gtkfind6-docs-a11y";
    const STEP_BOUND: Duration = Duration::from_secs(20);
    const PRESENT_PUMP: Duration = Duration::from_millis(800);
    const STATE_PUMP: Duration = Duration::from_millis(400);
    const WALK_TIMEOUT: Duration = Duration::from_secs(20);
    const WALK_BOUND: Duration = Duration::from_secs(30);
    const WINDOW_TITLE: &str = root_copy::WINDOW_TITLE;

    #[test]
    fn documents_names_are_visible_over_atspi_in_every_capability_state() {
        if std::env::var(SMOKE_ENV).is_err() {
            return;
        }
        match smoke_bus::private_session_bus() {
            Ok(bus) => eprintln!("documents a11y smoke runs on the private session bus {bus}"),
            Err(reason) => {
                eprintln!("documents a11y smoke refuses to run: {reason}");
                return;
            }
        }
        let data_dir = smoke_data_dir("docs-a11y");
        let log = Rc::new(SmokeLog::default());
        let application = libadwaita::Application::new(
            Some("com.opentranslate.desktop.smoke.translator.rn.gtkfind6docs"),
            gtk::gio::ApplicationFlags::NON_UNIQUE,
        );
        {
            let log = Rc::clone(&log);
            let data_dir = data_dir.clone();
            application.connect_activate(move |app| run_steps(app, &log, &data_dir));
        }
        let _ignored = application.run_with_args(&[SMOKE_APP_NAME]);
        let problems = log.problems();
        let _ignored = std::fs::remove_dir_all(&data_dir);
        assert!(
            problems.is_empty(),
            "documents a11y smoke problems: {problems:?}"
        );
    }

    fn run_steps(app: &libadwaita::Application, log: &Rc<SmokeLog>, data_dir: &Path) {
        let Some((endpoint, core, translator, bridge)) = build_session(log, data_dir, app) else {
            app.quit();
            return;
        };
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
        log.check(ready, "the seeded provider never reached the app state");
        if !ready {
            drop(endpoint);
            app.quit();
            return;
        }
        show_available_state(&documents, &translator);
        translator.window_present();
        documents.widgets.window.present();
        pump_for(&context, PRESENT_PUMP);
        check_displayed(log, &documents, &translator);
        let translating_text = documents.widgets.action.status_label.text().to_string();
        let nodes = walk(&context, log);
        if let Some(nodes) = &nodes {
            check_available(log, nodes, &translating_text);
            check_capability_named(
                log,
                nodes,
                docs_copy::CAPABILITY_AVAILABLE_FALLBACK,
                "when supported",
            );
            check_selected_document(log, nodes, true, "while a file is chosen");
        }
        show_checking_state(&documents);
        pump_for(&context, STATE_PUMP);
        if let Some(nodes) = walk(&context, log) {
            check_capability_named(
                log,
                &nodes,
                docs_copy::CAPABILITY_CHECKING,
                "while checking",
            );
        }
        show_unavailable_state(&documents);
        pump_for(&context, STATE_PUMP);
        let capability = &documents.widgets.capability;
        log.check(
            capability.container.is_visible()
                && !capability.group.is_visible()
                && capability.unavailable_page.is_visible(),
            "the unavailable state does not keep the named container with the status page inside it",
        );
        if let Some(nodes) = walk(&context, log) {
            check_capability_named(
                log,
                &nodes,
                docs_copy::CAPABILITY_UNSUPPORTED_FALLBACK,
                "when unsupported",
            );
            check_absent(
                log,
                &nodes,
                docs_copy::SUPPORTED_FORMATS_ACCESSIBLE,
                "when unsupported",
            );
        }
        show_no_file_state(&documents);
        pump_for(&context, STATE_PUMP);
        if let Some(nodes) = walk(&context, log) {
            check_selected_document(log, &nodes, false, "while no file is chosen");
        }
        drop(endpoint);
        app.quit();
    }

    fn walk(context: &glib::MainContext, log: &Rc<SmokeLog>) -> Option<Vec<VisibleNode>> {
        walk_visible_nodes(
            context,
            log,
            SMOKE_APP_NAME,
            WINDOW_TITLE,
            WALK_TIMEOUT,
            WALK_BOUND,
        )
    }

    fn show_available_state(
        documents: &Rc<DocumentsWindow>,
        translator: &Rc<crate::controller::TranslatorApp>,
    ) {
        {
            let mut docs = documents.session.state.borrow_mut();
            docs.checking = false;
            docs.status = Some(DocumentStatus {
                supported: true,
                formats: SUPPORTED_FORMATS.map(str::to_owned).to_vec(),
                message: docs_copy::CAPABILITY_AVAILABLE_FALLBACK.to_owned(),
            });
            docs.selection = Some(DocumentPickResponse {
                file_path: "/tmp/notes.txt".to_owned(),
                file_name: "notes.txt".to_owned(),
                extension: ".txt".to_owned(),
            });
            docs.translating = true;
            docs.error = Some(FormattedError {
                short: SHORT_TEXT.to_owned(),
                detail: DETAIL_TEXT.to_owned(),
                category: "unknown".to_owned(),
            });
            docs.details_open = true;
        }
        {
            let mut state = translator.state.borrow_mut();
            state.status_error = Some(SHORT_TEXT.to_owned());
            state.status_detail = Some(DETAIL_TEXT.to_owned());
            state.details_open = true;
        }
        documents.render();
        translator.render();
    }

    fn show_checking_state(documents: &Rc<DocumentsWindow>) {
        {
            let mut docs = documents.session.state.borrow_mut();
            docs.checking = true;
        }
        documents.render();
    }

    fn show_unavailable_state(documents: &Rc<DocumentsWindow>) {
        {
            let mut docs = documents.session.state.borrow_mut();
            docs.checking = false;
            docs.translating = false;
            docs.status = Some(DocumentStatus {
                supported: false,
                formats: Vec::new(),
                message: docs_copy::CAPABILITY_UNSUPPORTED_FALLBACK.to_owned(),
            });
        }
        documents.render();
    }

    fn show_no_file_state(documents: &Rc<DocumentsWindow>) {
        {
            let mut docs = documents.session.state.borrow_mut();
            docs.status = Some(DocumentStatus {
                supported: true,
                formats: SUPPORTED_FORMATS.map(str::to_owned).to_vec(),
                message: docs_copy::CAPABILITY_AVAILABLE_FALLBACK.to_owned(),
            });
            docs.selection = None;
            docs.error = None;
            docs.details_open = false;
        }
        documents.render();
    }

    fn check_displayed(
        log: &SmokeLog,
        documents: &DocumentsWindow,
        translator: &crate::controller::TranslatorApp,
    ) {
        log.check(
            documents.widgets.capability.container.is_visible()
                && documents.widgets.capability.formats_box.is_visible()
                && documents.widgets.error.root.is_visible()
                && documents.widgets.error.detail_panel.is_visible()
                && documents.widgets.action.status_label.is_visible()
                && translator.widgets.status.detail_panel.is_visible(),
            "a required documents or status widget stays hidden after the state was shown",
        );
    }
}
