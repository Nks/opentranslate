#[cfg(test)]
mod rows_dialogs_smoke {
    use std::cell::RefCell;
    use std::path::{Path, PathBuf};
    use std::rc::Rc;
    use std::sync::Arc;
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    use glib::timeout_add_local_once;
    use gtk::prelude::*;

    use crate::atspi_visible::{VisibleNode, VisibleNodesProbe, WalkOutcome};
    use crate::bridge::AsyncBridge;
    use crate::close::{CloseActions, GtkCloseActions};
    use crate::controller::TranslatorApp;
    use crate::copy as root_copy;
    use crate::settings::SettingsWindow;
    use crate::settings::copy;
    use crate::smoke_bus;
    use crate::smoke_support::{SmokeLog, build_core};

    const SMOKE_ENV: &str = "OPENTRANSLATE_SMOKE_DISPLAY";
    const SMOKE_APP_NAME: &str = "opentranslate-linux-smoke-rows";
    const WALK_BOUND: Duration = Duration::from_secs(8);
    const GIVE_UP_BOUND: Duration = Duration::from_secs(45);
    const EXPECTED_NODES: [(&str, &str); 6] = [
        ("combo box", copy::RETENTION_ACCESSIBLE),
        ("combo box", copy::THEME_LABEL),
        ("dialog", copy::RESET_DIALOG_TITLE),
        ("dialog", root_copy::CLOSE_TITLE),
        ("push button", root_copy::CLOSE_HIDE_ACCESSIBLE),
        ("push button", root_copy::CLOSE_QUIT_ACCESSIBLE),
    ];

    fn smoke_data_dir() -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        PathBuf::from(format!(
            "/tmp/translator-rn-gtkfind3-rows-smoke-{}-{nanos}",
            std::process::id()
        ))
    }

    #[test]
    fn rows_and_dialogs_expose_their_app_names_over_atspi() {
        if std::env::var(SMOKE_ENV).is_err() {
            return;
        }
        match smoke_bus::private_session_bus() {
            Ok(bus) => {
                eprintln!("rows smoke runs on the private session bus {bus} the harness created");
            }
            Err(reason) => {
                eprintln!("rows smoke refuses to run: {reason}");
                return;
            }
        }
        let data_dir = smoke_data_dir();
        let log = Rc::new(SmokeLog::default());
        let application = libadwaita::Application::new(
            Some("com.opentranslate.desktop.smoke.translator.rn.gtkfind3rows"),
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
        assert!(problems.is_empty(), "rows smoke problems: {problems:?}");
    }

    fn run_steps(app: &libadwaita::Application, log: &Rc<SmokeLog>, data_dir: &Path) {
        let Some(core) = build_core(log, data_dir) else {
            app.quit();
            return;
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
            Rc::clone(&translator),
            None,
            Arc::clone(&tray),
            Arc::new(std::sync::atomic::AtomicBool::new(false)),
        );
        settings.wire_signals();
        settings.show();
        settings
            .widgets
            .advanced
            .reset_button
            .emit_by_name::<()>("clicked", &[]);
        let close_actions = GtkCloseActions::new(
            Rc::clone(&translator),
            app.clone(),
            Arc::clone(&core),
            Rc::clone(&bridge),
        );
        close_actions.present_choices(Box::new(|_choice, _remember| {}));
        let probe = Rc::new(RefCell::new(VisibleNodesProbe::start(
            SMOKE_APP_NAME.to_owned(),
            copy::SETTINGS_TITLE.to_owned(),
            WALK_BOUND,
        )));
        let state = Rc::new(RefCell::new((Instant::now(), Vec::new())));
        let app_deadline = app.clone();
        let probe_deadline = Rc::clone(&probe);
        let state_deadline = Rc::clone(&state);
        let log_deadline = Rc::clone(log);
        timeout_add_local_once(GIVE_UP_BOUND, move || {
            finish(&log_deadline, &state_deadline.borrow().1, true);
            probe_deadline.borrow_mut().stop();
            app_deadline.quit();
        });
        {
            let log = Rc::clone(log);
            let app = app.clone();
            let probe = Rc::clone(&probe);
            let state = Rc::clone(&state);
            glib::timeout_add_local(Duration::from_millis(200), move || {
                let outcome = probe.borrow().poll();
                let Some(outcome) = outcome else {
                    return glib::ControlFlow::Continue;
                };
                match outcome {
                    WalkOutcome::Nodes(collected) => {
                        let nodes = walk_names(collected);
                        if missing_nodes(&nodes).is_empty() {
                            finish(&log, &nodes, false);
                            probe.borrow_mut().stop();
                            app.quit();
                            return glib::ControlFlow::Break;
                        }
                        let started_at = state.borrow().0;
                        if started_at.elapsed() >= Duration::from_secs(15) {
                            finish(&log, &nodes, true);
                            probe.borrow_mut().stop();
                            app.quit();
                            return glib::ControlFlow::Break;
                        }
                        *state.borrow_mut() = (started_at, nodes);
                        probe.borrow_mut().stop();
                        *probe.borrow_mut() = VisibleNodesProbe::start(
                            SMOKE_APP_NAME.to_owned(),
                            copy::SETTINGS_TITLE.to_owned(),
                            WALK_BOUND,
                        );
                    }
                    WalkOutcome::Failed(reason) => {
                        log.check(false, &format!("atspi probe failed: {reason}"));
                        probe.borrow_mut().stop();
                        *probe.borrow_mut() = VisibleNodesProbe::start(
                            SMOKE_APP_NAME.to_owned(),
                            copy::SETTINGS_TITLE.to_owned(),
                            WALK_BOUND,
                        );
                    }
                }
                glib::ControlFlow::Continue
            });
        }
    }

    fn walk_names(nodes: Vec<VisibleNode>) -> Vec<(String, String, String)> {
        nodes
            .into_iter()
            .map(|node| (node.role, node.name, node.text))
            .collect()
    }

    fn missing_nodes(nodes: &[(String, String, String)]) -> Vec<String> {
        let mut missing = Vec::new();
        for (role, name) in EXPECTED_NODES {
            let found = nodes
                .iter()
                .any(|(node_role, node_name, _)| node_role == role && node_name == name);
            if !found {
                missing.push(format!("{role} named {name:?}"));
            }
        }
        missing
    }

    fn finish(log: &SmokeLog, nodes: &[(String, String, String)], timed_out: bool) {
        if timed_out {
            eprintln!("rows smoke final node dump: {nodes:?}");
        }
        for problem in missing_nodes(nodes) {
            log.check(false, &format!("no {problem} over AT-SPI"));
        }
        let titled = nodes
            .iter()
            .any(|(role, name, _)| role == "combo box" && name == copy::RETENTION_LABEL);
        log.check(
            !titled,
            "a combo box still reports the visible row title as its name",
        );
        for name in [
            root_copy::CLOSE_HIDE_ACCESSIBLE,
            root_copy::CLOSE_QUIT_ACCESSIBLE,
        ] {
            let count = nodes
                .iter()
                .filter(|(role, node_name, _)| role == "push button" && node_name == name)
                .count();
            log.check(
                count == 1,
                &format!("push buttons named {name:?} over AT-SPI: {count}, expected exactly one"),
            );
        }
        let doubled = [root_copy::CLOSE_HIDE_LABEL, root_copy::CLOSE_QUIT_LABEL]
            .iter()
            .any(|label| {
                let doubled_name = format!("{label} {label}");
                nodes
                    .iter()
                    .any(|(_, node_name, _)| node_name == &doubled_name)
            });
        log.check(
            !doubled,
            "a close dialog button exposes its doubled text as its name",
        );
    }
}
