#[cfg(test)]
mod reset_edits_smoke {
    use std::cell::RefCell;
    use std::path::{Path, PathBuf};
    use std::rc::Rc;
    use std::sync::Arc;
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    use glib::timeout_add_local_once;
    use gtk::prelude::*;
    use libadwaita::prelude::*;
    use opentranslate_core::deps::{PathDataDir, TokioSleeper};
    use opentranslate_core::settings::SettingsPlatform;
    use opentranslate_core::types::secrets::SecretsTestRequest;
    use opentranslate_core::types::settings::{SettingsPatch, Theme};
    use opentranslate_core::{Clock, Core, CoreDeps, CoreEvents, NoopCoreEvents, SecretsVault};
    use serde_json::json;

    use crate::bridge::AsyncBridge;
    use crate::controller::TranslatorApp;
    use crate::deps::{SystemClock, UuidV4Source};
    use crate::settings::SettingsWindow;
    use crate::settings::copy;
    use crate::smoke_bus;

    const SMOKE_ENV: &str = "OPENTRANSLATE_SMOKE_DISPLAY";
    const SMOKE_APP_NAME: &str = "opentranslate-linux-smoke-reset-edits";
    const COMPLETION_BOUND: Duration = Duration::from_secs(20);
    const GIVE_UP_BOUND: Duration = Duration::from_secs(45);
    const THEME_DARK_INDEX: u32 = 2;
    const EDITED_DEBOUNCE: f64 = 500.0;
    const TYPED_API_KEY: &str = "test-libre-key";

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
            "/tmp/translator-rn-gtkfind3-reset-edits-smoke-{}-{nanos}",
            std::process::id()
        ))
    }

    #[test]
    fn reset_after_typed_edits_toasts_the_success() {
        if std::env::var(SMOKE_ENV).is_err() {
            return;
        }
        match smoke_bus::private_session_bus() {
            Ok(bus) => {
                eprintln!("reset-edits smoke runs on the private session bus {bus}");
            }
            Err(reason) => {
                eprintln!("reset-edits smoke refuses to run: {reason}");
                return;
            }
        }
        let data_dir = smoke_data_dir();
        let log = Rc::new(SmokeLog::default());
        let application = libadwaita::Application::new(
            Some("com.opentranslate.desktop.smoke.translator.rn.gtkfind3edits"),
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
        let problems = log.problems.take();
        let _ignored = std::fs::remove_dir_all(&data_dir);
        assert!(
            problems.is_empty(),
            "reset-edits smoke problems: {problems:?}"
        );
    }

    fn build_core(log: &Rc<SmokeLog>, data_dir: &Path) -> Option<Arc<Core>> {
        if libadwaita::init().is_err() {
            log.check(false, "libadwaita init failed");
            return None;
        }
        if std::fs::create_dir_all(data_dir).is_err() {
            log.check(false, "smoke temp dir could not be created");
            return None;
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
                return None;
            }
        };
        seed_active_provider(log, &core);
        Some(core)
    }

    fn seed_active_provider(log: &Rc<SmokeLog>, core: &Arc<Core>) {
        let active = json!({
            "providerId": "libretranslate",
            "sourceSelection": { "mode": "auto" },
            "targetLanguage": "ru",
        });
        let patch = SettingsPatch {
            app: Some(json!({ "activeProvider": active })),
            providers: Some(json!({ "libretranslate": { "enabled": true } })),
        };
        if core.settings_update(&patch).is_err() {
            log.check(false, "smoke could not seed the active provider");
        }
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
        let window = SettingsWindow::new(
            Arc::clone(&core),
            Rc::clone(&bridge),
            translator,
            None,
            Arc::clone(&tray),
            Arc::new(std::sync::atomic::AtomicBool::new(false)),
        );
        window.wire_signals();
        window.show();
        let app_deadline = app.clone();
        timeout_add_local_once(GIVE_UP_BOUND, move || {
            app_deadline.quit();
        });
        watch_reset_after_edits(app, log, &core, &window);
    }

    fn type_the_scenario_edits(window: &Rc<SettingsWindow>) {
        window
            .widgets
            .general
            .theme_combo
            .set_selected(THEME_DARK_INDEX);
        window
            .widgets
            .general
            .debounce_spin
            .set_value(EDITED_DEBOUNCE);
        let libre = window
            .widgets
            .providers
            .iter()
            .find(|controls| controls.id == "libretranslate");
        if let Some(secret) = libre.and_then(|controls| controls.secrets.first()) {
            secret.entry.set_text(TYPED_API_KEY);
        }
        window
            .widgets
            .window
            .set_visible_page(&window.widgets.advanced.page);
    }

    fn watch_reset_after_edits(
        app: &libadwaita::Application,
        log: &Rc<SmokeLog>,
        core: &Arc<Core>,
        window: &Rc<SettingsWindow>,
    ) {
        let started = Rc::new(RefCell::new(None::<Instant>));
        {
            let log = Rc::clone(log);
            let app = app.clone();
            let core = Arc::clone(core);
            let window = Rc::clone(window);
            let started = Rc::clone(&started);
            glib::timeout_add_local(Duration::from_millis(100), move || {
                if !window.session.state.borrow().loaded {
                    return glib::ControlFlow::Continue;
                }
                if started.borrow().is_none() {
                    type_the_scenario_edits(&window);
                    window
                        .widgets
                        .advanced
                        .reset_button
                        .emit_by_name::<()>("clicked", &[]);
                    let Some(dialog) = window.reset_dialog.borrow().clone() else {
                        log.check(false, "reset dialog did not open");
                        app.quit();
                        return glib::ControlFlow::Break;
                    };
                    dialog.response(gtk::ResponseType::Ok);
                    *started.borrow_mut() = Some(Instant::now());
                    return glib::ControlFlow::Continue;
                }
                let elapsed = started
                    .borrow()
                    .map_or(Duration::ZERO, |started_at| started_at.elapsed());
                let closed = window.reset_dialog.borrow().is_none();
                let toast_shown = toast_present(&window.widgets.window, copy::RESET_SUCCESS_TOAST);
                if !closed || !toast_shown {
                    if elapsed >= COMPLETION_BOUND {
                        log.check(
                            false,
                            &format!(
                                "the reset success toast did not reach the settings window within {elapsed:?}"
                            ),
                        );
                        app.quit();
                        return glib::ControlFlow::Break;
                    }
                    return glib::ControlFlow::Continue;
                }
                check_after_reset(&log, &core);
                app.quit();
                glib::ControlFlow::Break
            });
        }
    }

    fn check_after_reset(log: &Rc<SmokeLog>, core: &Arc<Core>) {
        let back_to_defaults = core
            .settings_get()
            .is_ok_and(|snapshot| snapshot.app.theme == Theme::System);
        log.check(back_to_defaults, "settings did not return to defaults");
        let kept = core
            .secrets_test(&SecretsTestRequest {
                provider_id: Some(json!("libretranslate")),
            })
            .is_ok_and(|response| response.present);
        log.check(kept, "the typed api key did not survive the reset");
    }

    fn toast_present(window: &libadwaita::PreferencesWindow, text: &str) -> bool {
        widget_contains_label(&window.clone().upcast::<gtk::Widget>(), text)
    }

    fn widget_contains_label(widget: &gtk::Widget, text: &str) -> bool {
        if let Some(label) = widget.downcast_ref::<gtk::Label>()
            && label.text().as_str() == text
        {
            return true;
        }
        let mut child = widget.first_child();
        while let Some(node) = child {
            if widget_contains_label(&node, text) {
                return true;
            }
            child = node.next_sibling();
        }
        false
    }
}
