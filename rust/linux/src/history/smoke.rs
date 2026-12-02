#[cfg(test)]
mod display_smoke {
    use std::path::Path;
    use std::rc::Rc;
    use std::sync::Arc;
    use std::time::Duration;

    use glib::timeout_add_local_once;
    use gtk::prelude::*;
    use opentranslate_core::Core;
    use opentranslate_core::types::history::HistoryAddRequest;
    use serde_json::json;

    use crate::bridge::AsyncBridge;
    use crate::history::{CoreHistoryPort, HistoryPort, HistoryWindow};
    use crate::smoke_support::{SmokeLog, build_core};

    const SMOKE_ENV: &str = "OPENTRANSLATE_SMOKE_DISPLAY";
    const SMOKE_APP_NAME: &str = "opentranslate-linux-smoke-history";

    fn smoke_data_dir() -> std::path::PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        std::path::PathBuf::from(format!(
            "/tmp/translator-rn-gtkhistdocs-smoke-history-{}-{nanos}",
            std::process::id()
        ))
    }

    fn seed_entry(core: &Core) {
        let request = HistoryAddRequest {
            source_text: Some(json!("Hello")),
            translated_text: Some(json!("Hallo")),
            source_language_code: Some(json!("en")),
            target_language_code: Some(json!("de")),
            provider: Some(json!("libretranslate")),
        };
        assert!(
            core.history_add(&request)
                .is_ok_and(|stored| stored.is_some())
        );
    }

    #[test]
    fn history_window_lists_a_seeded_row_and_clears_it_on_a_display() {
        if std::env::var(SMOKE_ENV).is_err() {
            return;
        }
        let data_dir = smoke_data_dir();
        let log = Rc::new(SmokeLog::default());
        let application = libadwaita::Application::new(
            Some("com.opentranslate.desktop.smoke.translator.rn.gtkhistdocs.history"),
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
        let Some(core) = build_core(log, data_dir) else {
            app.quit();
            return;
        };
        seed_entry(&core);
        let bridge = match AsyncBridge::new(&glib::MainContext::default()) {
            Ok(bridge) => Rc::new(bridge),
            Err(message) => {
                log.check(false, &format!("smoke async bridge failed: {message}"));
                app.quit();
                return;
            }
        };
        let port: Rc<dyn HistoryPort> =
            Rc::new(CoreHistoryPort::new(Arc::clone(&core), Rc::clone(&bridge)));
        let window = HistoryWindow::new(app, port, Rc::new(|_entry| {}), Rc::new(|| {}));
        window.wire_signals();
        window.show_window();
        {
            let log = Rc::clone(log);
            let window = Rc::clone(&window);
            let core = Arc::clone(&core);
            let app = app.clone();
            timeout_add_local_once(Duration::from_millis(600), move || {
                log.check(
                    window.widgets.list.row_at_index(0).is_some(),
                    "seeded row rendered",
                );
                log.check(
                    window.widgets.clear_all.is_visible(),
                    "clear all shown with rows",
                );
                window.widgets.clear_all.emit_clicked();
                {
                    let log = Rc::clone(&log);
                    let window = Rc::clone(&window);
                    let core = Arc::clone(&core);
                    timeout_add_local_once(Duration::from_millis(600), move || {
                        log.check(
                            window.widgets.list.row_at_index(0).is_none(),
                            "clear removed every row",
                        );
                        log.check(
                            core.history_list(
                                &opentranslate_core::types::history::HistoryListRequest::default(),
                            )
                            .is_ok_and(|rows| rows.is_empty()),
                            "clear landed in the store",
                        );
                        log.check(
                            !window.widgets.clear_all.is_visible(),
                            "clear all hidden when empty",
                        );
                        window.widgets.window.close();
                        log.check(
                            !window.widgets.window.is_visible(),
                            "history window hidden after close",
                        );
                        app.quit();
                    });
                }
            });
        }
    }
}
