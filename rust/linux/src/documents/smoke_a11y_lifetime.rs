#[cfg(test)]
mod documents_a11y_lifetime_smoke {
    use std::path::{Path, PathBuf};
    use std::rc::Rc;
    use std::sync::{Arc, Mutex, PoisonError};
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use glib::LogLevel;
    use gtk::prelude::*;
    use opentranslate_core::Core;
    use opentranslate_core::FormattedError;
    use opentranslate_core::types::documents::{DocumentPickResponse, DocumentStatus};

    use crate::bridge::AsyncBridge;
    use crate::controller::TranslatorApp;
    use crate::documents::copy as docs_copy;
    use crate::documents::{DocumentsWindow, GioFolderRevealer};
    use crate::settings::smoke_endpoint::build_session;
    use crate::smoke_bus;
    use crate::smoke_support::{SmokeLog, pump_for, settle};

    const SMOKE_ENV: &str = "OPENTRANSLATE_SMOKE_DISPLAY";
    const SMOKE_APP_NAME: &str = "translator-rn-gtkfind8-docs-a11y-lifetime";
    const SMOKE_APP_ID: &str = "com.opentranslate.desktop.smoke.translator.rn.gtkfind8docslifetime";
    const STEP_BOUND: Duration = Duration::from_secs(20);
    const SHOW_PUMP: Duration = Duration::from_millis(600);
    const DESTROY_PUMP: Duration = Duration::from_millis(300);

    static CAPTURED_CRITICALS: Mutex<Vec<String>> = Mutex::new(Vec::new());

    #[test]
    fn destroying_the_documents_window_twice_leaves_no_critical_and_no_helper_label() {
        if std::env::var(SMOKE_ENV).is_err() {
            return;
        }
        match smoke_bus::private_session_bus() {
            Ok(bus) => {
                eprintln!("documents a11y lifetime smoke runs on the private session bus {bus}");
            }
            Err(reason) => {
                eprintln!("documents a11y lifetime smoke refuses to run: {reason}");
                return;
            }
        }
        let data_dir = lifetime_data_dir();
        let log = Rc::new(SmokeLog::default());
        let application = libadwaita::Application::new(
            Some(SMOKE_APP_ID),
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
            "documents a11y lifetime smoke problems: {problems:?}"
        );
    }

    fn lifetime_data_dir() -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        PathBuf::from(format!(
            "/tmp/translator-rn-gtkfind8-docs-a11y-lifetime-{}-{nanos}",
            std::process::id()
        ))
    }

    fn run_steps(app: &libadwaita::Application, log: &Rc<SmokeLog>, data_dir: &Path) {
        take_criticals().clear();
        glib::log_set_default_handler(capture_critical);
        let Some((endpoint, core, translator, bridge)) = build_session(log, data_dir, app) else {
            glib::log_unset_default_handler();
            app.quit();
            return;
        };
        let context = glib::MainContext::default();
        let ready = settle(&context, STEP_BOUND, || {
            translator.state.borrow().has_configured_provider()
        });
        log.check(ready, "the seeded provider never reached the app state");
        if ready {
            for cycle in 1..=2 {
                open_and_destroy(log, app, &context, &core, &bridge, &translator, cycle);
            }
        }
        let criticals = take_criticals();
        glib::log_unset_default_handler();
        log.check(
            criticals.is_empty(),
            &format!("GTK or GLib logged criticals while the documents windows were destroyed: {criticals:?}"),
        );
        drop(endpoint);
        app.quit();
    }

    fn open_and_destroy(
        log: &Rc<SmokeLog>,
        app: &libadwaita::Application,
        context: &glib::MainContext,
        core: &Arc<Core>,
        bridge: &Rc<AsyncBridge>,
        translator: &Rc<TranslatorApp>,
        cycle: u32,
    ) {
        let documents = DocumentsWindow::new(
            Arc::clone(core),
            Rc::clone(bridge),
            app,
            Rc::clone(translator),
            Rc::new(GioFolderRevealer),
            Rc::new(|| {}),
        );
        documents.wire_signals();
        documents.show_window();
        {
            let mut docs = documents.session.state.borrow_mut();
            docs.checking = false;
            docs.status = Some(DocumentStatus {
                supported: true,
                formats: vec![".txt".to_owned()],
                message: docs_copy::CAPABILITY_AVAILABLE_FALLBACK.to_owned(),
            });
            docs.selection = Some(DocumentPickResponse {
                file_path: "/tmp/notes.txt".to_owned(),
                file_name: "notes.txt".to_owned(),
                extension: ".txt".to_owned(),
            });
            docs.translating = true;
            docs.error = Some(FormattedError {
                short: format!("lifetime alert {cycle}"),
                detail: format!("lifetime detail {cycle}"),
                category: "unknown".to_owned(),
            });
            docs.details_open = true;
        }
        documents.render();
        documents.widgets.window.present();
        pump_for(context, SHOW_PUMP);
        let category_source = documents.widgets.error.category_label_source.clone();
        let detail_source = documents.widgets.error.detail_label_source.clone();
        let status_source = documents.widgets.action.status_label_source.clone();
        let name_source = glib::WeakRef::new();
        name_source.set(Some(&documents.widgets.drop_zone.name_source));
        documents.widgets.window.destroy();
        drop(documents);
        pump_for(context, DESTROY_PUMP);
        log.check(
            category_source.upgrade().is_none(),
            &format!(
                "the Error category helper label survived destroying documents window {cycle}"
            ),
        );
        log.check(
            detail_source.upgrade().is_none(),
            &format!(
                "the Full error detail helper label survived destroying documents window {cycle}"
            ),
        );
        log.check(
            status_source.upgrade().is_none(),
            &format!(
                "the Translating document helper label survived destroying documents window {cycle}"
            ),
        );
        log.check(
            name_source.upgrade().is_none(),
            &format!(
                "the Selected document helper label survived destroying documents window {cycle}"
            ),
        );
    }

    fn capture_critical(domain: Option<&str>, level: LogLevel, message: &str) {
        if matches!(level, LogLevel::Critical | LogLevel::Error) {
            CAPTURED_CRITICALS
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(format!("{level:?} {}: {message}", domain.unwrap_or("")));
        }
    }

    fn take_criticals() -> Vec<String> {
        std::mem::take(
            &mut *CAPTURED_CRITICALS
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
        )
    }
}
