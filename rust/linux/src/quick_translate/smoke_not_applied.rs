#[cfg(test)]
mod chord_not_applied_smoke {
    use std::path::{Path, PathBuf};
    use std::rc::Rc;
    use std::sync::Arc;
    use std::thread;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use gtk::prelude::*;
    use opentranslate_core::KeyEvent;

    use crate::bridge::AsyncBridge;
    use crate::controller::TranslatorApp;
    use crate::copy;
    use crate::quick_translate::QuickTranslateRuntime;
    use crate::quick_translate::availability::ChordAvailability;
    use crate::quick_translate::notices::{attach_chord_notice, notice_channel};
    use crate::smoke_support::{
        SmokeLog, build_core, pump_for, settle, toplevel_button, toplevel_contains_text,
        toplevel_shows_title, toplevels_containing_text,
    };

    const SMOKE_ENV: &str = "OPENTRANSLATE_SMOKE_DISPLAY";
    const SMOKE_APP_ID: &str = "com.opentranslate.desktop.smoke.translator.rn.gtkclose.notapplied";
    const SMOKE_APP_NAME: &str = "opentranslate-linux-smoke-notapplied";
    const SETTLE_BOUND: Duration = Duration::from_secs(8);
    const WORKING_ACCELERATOR: &str = "CommandOrControl+C+C";
    const FAILING_ACCELERATOR: &str = "Alt+Shift+C+C";
    const OTHER_FAILING_ACCELERATOR: &str = "Alt+Shift+T+T";

    #[test]
    fn failing_chord_registration_shows_the_not_applied_dialog_once() {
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
            "not-applied smoke problems: {problems:?}"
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
        let (notice_sender, notice_receiver) = notice_channel();
        let runtime = Arc::new(QuickTranslateRuntime::new(
            Arc::clone(&core),
            bridge.runtime_handle(),
            ChordAvailability::X11,
            notice_sender,
        ));
        let translator = TranslatorApp::new(Arc::clone(&core), Rc::clone(&bridge), app);
        attach_chord_notice(&context, notice_receiver, &translator);
        translator.window_present();
        runtime.apply(WORKING_ACCELERATOR, true);
        runtime.apply(FAILING_ACCELERATOR, true);
        let shown = settle(&context, SETTLE_BOUND, || {
            toplevel_contains_text(copy::QT_NOT_APPLIED_MESSAGE)
        });
        log.check(
            shown,
            "a failing chord registration shows the not-applied dialog",
        );
        log.check(
            toplevel_shows_title(copy::QT_NOT_APPLIED_MESSAGE, copy::QT_NOT_APPLIED_TITLE),
            "the dialog shows its title as the heading of its body, the GNOME way without a header bar",
        );
        log.check(
            toplevel_contains_text("The previous shortcut \"Ctrl+C+C\" remains active."),
            "the dialog names the previous shortcut that stays active",
        );
        log.check(
            toplevel_contains_text("Details: Primary modifier"),
            "the dialog carries the registrar reason",
        );
        runtime.apply(FAILING_ACCELERATOR, true);
        pump_for(&context, Duration::from_millis(300));
        log.check(
            dialog_count() == 1,
            "the same failing registration shows the dialog only once",
        );
        if let Some(ok) = toplevel_button(copy::QT_NOT_APPLIED_MESSAGE, copy::DIALOG_OK_LABEL) {
            ok.emit_by_name::<()>("clicked", &[]);
        } else {
            log.check(false, "the not-applied dialog carries an OK button");
        }
        let dismissed = settle(&context, SETTLE_BOUND, || dialog_count() == 0);
        log.check(dismissed, "the OK button dismisses the not-applied dialog");
        runtime.apply(FAILING_ACCELERATOR, true);
        pump_for(&context, Duration::from_millis(300));
        log.check(
            dialog_count() == 0,
            "the dismissed failure does not return for the same accelerator",
        );
        runtime.apply(OTHER_FAILING_ACCELERATOR, true);
        let renewed = settle(&context, SETTLE_BOUND, || dialog_count() == 1);
        log.check(
            renewed,
            "a different failing registration shows the dialog again",
        );
        if let Some(ok) = toplevel_button(copy::QT_NOT_APPLIED_MESSAGE, copy::DIALOG_OK_LABEL) {
            ok.emit_by_name::<()>("clicked", &[]);
        }
        let first = core.chord_key_down(&double_tap_key());
        thread::sleep(Duration::from_millis(5));
        let second = core.chord_key_down(&double_tap_key());
        log.check(
            !first && second,
            "the old chord stays registered after the failed re-registration",
        );
        runtime.shutdown();
    }

    fn double_tap_key() -> KeyEvent {
        KeyEvent {
            key: "C".to_owned(),
            meta: false,
            ctrl: true,
            alt: false,
            shift: false,
        }
    }

    fn dialog_count() -> usize {
        toplevels_containing_text(copy::QT_NOT_APPLIED_MESSAGE).len()
    }

    fn smoke_data_dir() -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        PathBuf::from(format!(
            "/tmp/translator-rn-gtkclose-notapplied-{}-{nanos}",
            std::process::id()
        ))
    }
}
