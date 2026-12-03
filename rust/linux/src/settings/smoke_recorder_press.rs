#[cfg(test)]
mod recorder_window_shortcut_smoke {
    use std::path::{Path, PathBuf};
    use std::rc::Rc;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::thread;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use gtk::prelude::*;

    use crate::bridge::AsyncBridge;
    use crate::controller::TranslatorApp;
    use crate::quick_translate::key_table::{KEYSYM_LOWER_Q, KEYSYM_LOWER_W};
    use crate::settings::SettingsWindow;
    use crate::settings::copy as settings_copy;
    use crate::smoke_press::press_control_key;
    use crate::smoke_support::{
        SmokeLog, build_core, settle, toplevel_button, toplevel_contains_text,
        toplevels_containing_text,
    };

    const SMOKE_ENV: &str = "OPENTRANSLATE_SMOKE_DISPLAY";
    const SMOKE_APP_ID: &str = "com.opentranslate.desktop.smoke.translator.rn.gtkclose.recorder";
    const SMOKE_APP_NAME: &str = "opentranslate-linux-smoke-recorder";
    const SETTLE_BOUND: Duration = Duration::from_secs(8);
    const DEFAULT_BUTTON: &str = "Ctrl+C+C";
    const RECORDED_W: &str = "Ctrl+W+W";
    const RECORDED_Q: &str = "Ctrl+Q+Q";

    #[test]
    fn the_recorder_still_gets_ctrl_w_and_ctrl_q_while_window_shortcuts_are_installed() {
        if std::env::var(SMOKE_ENV).is_err() {
            return;
        }
        let data_dir = smoke_data_dir();
        let log = Rc::new(SmokeLog::default());
        let application = libadwaita::Application::new(
            Some(SMOKE_APP_ID),
            gtk::gio::ApplicationFlags::NON_UNIQUE,
        );
        {
            let log = Rc::clone(&log);
            let data_dir = data_dir.clone();
            application.connect_activate(move |app| {
                run_steps(app, &log, &data_dir);
                app.quit();
            });
        }
        let _ignored = application.run_with_args(&[SMOKE_APP_NAME]);
        let problems = log.problems();
        let _ignored = std::fs::remove_dir_all(&data_dir);
        assert!(
            problems.is_empty(),
            "recorder press smoke problems: {problems:?}"
        );
    }

    fn run_steps(app: &libadwaita::Application, log: &Rc<SmokeLog>, data_dir: &Path) {
        let Some(core) = build_core(log, data_dir) else {
            return;
        };
        let context = glib::MainContext::default();
        let bridge = match AsyncBridge::new(&context) {
            Ok(bridge) => Rc::new(bridge),
            Err(message) => {
                log.check(false, &format!("smoke async bridge failed: {message}"));
                return;
            }
        };
        let translator = TranslatorApp::new(Arc::clone(&core), Rc::clone(&bridge), app);
        let quitting = Arc::new(AtomicBool::new(false));
        let settings = SettingsWindow::new(
            Arc::clone(&core),
            Rc::clone(&bridge),
            Rc::clone(&translator),
            None,
            Arc::new(crate::tray::TrayState::new()),
            Arc::clone(&quitting),
        );
        settings.wire_signals();
        settings.show();
        let shown = settle(&context, SETTLE_BOUND, settings_window_visible);
        log.check(shown, "the smoke settings window is visible");
        record_and_press(log, &context, DEFAULT_BUTTON, KEYSYM_LOWER_W);
        let w_recorded = settle(&context, SETTLE_BOUND, || {
            toplevel_contains_text(RECORDED_W)
        });
        log.check(
            w_recorded,
            "the recorder captured Ctrl+W while the window shortcuts are installed",
        );
        log.check(
            settings_window_visible(),
            "recording Ctrl+W did not close the settings window",
        );
        log.check(
            !quitting.load(Ordering::SeqCst),
            "recording Ctrl+W did not quit the app",
        );
        record_and_press(log, &context, RECORDED_W, KEYSYM_LOWER_Q);
        let q_recorded = settle(&context, SETTLE_BOUND, || {
            toplevel_contains_text(RECORDED_Q)
        });
        log.check(
            q_recorded,
            "the recorder captured Ctrl+Q while the window shortcuts are installed",
        );
        log.check(
            !quitting.load(Ordering::SeqCst),
            "recording Ctrl+Q did not quit the app",
        );
    }

    fn record_and_press(
        log: &Rc<SmokeLog>,
        context: &glib::MainContext,
        button_text: &str,
        keysym: u32,
    ) {
        if let Some(button) = toplevel_button(settings_copy::RECORDER_ROW_LABEL, button_text) {
            button.emit_by_name::<()>("clicked", &[]);
        } else {
            log.check(false, "the recorder button is present for the toggle");
            return;
        }
        settle(context, SETTLE_BOUND, || {
            toplevel_contains_text(settings_copy::RECORDER_RECORDING)
        });
        let pressed = thread::spawn(move || press_control_key(SMOKE_APP_NAME, keysym));
        match pressed.join() {
            Ok(Ok(())) => {}
            Ok(Err(reason)) => log.check(false, &format!("recorder press failed: {reason}")),
            Err(_) => log.check(false, "recorder press thread panicked"),
        }
    }

    fn settings_window_visible() -> bool {
        toplevels_containing_text(settings_copy::RECORDER_ROW_LABEL)
            .into_iter()
            .any(|widget| {
                widget
                    .downcast_ref::<gtk::Window>()
                    .is_some_and(WidgetExt::is_visible)
            })
    }

    fn smoke_data_dir() -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        PathBuf::from(format!(
            "/tmp/translator-rn-gtkclose-recorder-{}-{nanos}",
            std::process::id()
        ))
    }
}
