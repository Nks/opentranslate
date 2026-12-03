#[cfg(test)]
mod chord_unavailable_smoke {
    use std::path::{Path, PathBuf};
    use std::rc::Rc;
    use std::sync::Arc;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use gtk::prelude::*;

    use crate::bridge::AsyncBridge;
    use crate::controller::TranslatorApp;
    use crate::copy;
    use crate::quick_translate::QuickTranslateRuntime;
    use crate::quick_translate::availability::ChordAvailability;
    use crate::quick_translate::notices::{attach_chord_notice, notice_channel};
    use crate::smoke_support::{
        SmokeLog, build_core, pump_for, settle, toplevel_contains_text, toplevel_shows_title,
    };

    const SMOKE_ENV: &str = "OPENTRANSLATE_SMOKE_DISPLAY";
    const SMOKE_APP_ID: &str = "com.opentranslate.desktop.smoke.translator.rn.gtkclose.unavailable";
    const SMOKE_APP_NAME: &str = "opentranslate-linux-smoke-unavailable";
    const SETTLE_BOUND: Duration = Duration::from_secs(8);
    const WORKING_ACCELERATOR: &str = "CommandOrControl+C+C";
    const REJECTED_ACCELERATOR: &str = "Alt+C+C";

    #[test]
    fn rejected_accelerator_at_launch_warns_quick_translate_unavailable() {
        run_case("launch", |log, runtime, context| {
            runtime.apply(REJECTED_ACCELERATOR, true);
            let shown = settle(context, SETTLE_BOUND, || {
                toplevel_contains_text(copy::QT_UNAVAILABLE_MESSAGE)
            });
            log.check(
                shown,
                "a rejected accelerator at launch shows the unavailable dialog",
            );
            log.check(
                toplevel_shows_title(copy::QT_UNAVAILABLE_MESSAGE, copy::QT_UNAVAILABLE_TITLE),
                "the unavailable dialog shows its title as the heading of its body, the GNOME way without a header bar",
            );
            log.check(
                toplevel_contains_text("Could not start the global key observer."),
                "the unavailable dialog carries the detailOther copy",
            );
            log.check(
                !toplevel_contains_text(copy::QT_NOT_APPLIED_MESSAGE),
                "the launch failure is not shown as the not-applied dialog",
            );
        });
    }

    #[test]
    fn enabling_after_a_disable_warns_unavailable_not_not_applied() {
        run_case("enable", |log, runtime, context| {
            runtime.apply(WORKING_ACCELERATOR, true);
            runtime.apply(WORKING_ACCELERATOR, false);
            runtime.apply(REJECTED_ACCELERATOR, true);
            let shown = settle(context, SETTLE_BOUND, || {
                toplevel_contains_text(copy::QT_UNAVAILABLE_MESSAGE)
            });
            log.check(
                shown,
                "enabling after a disabled state shows the unavailable dialog",
            );
            log.check(
                !toplevel_contains_text(copy::QT_NOT_APPLIED_MESSAGE),
                "the enable failure is not shown as the not-applied dialog",
            );
        });
    }

    fn run_case(
        tag: &str,
        check: impl Fn(&SmokeLog, &QuickTranslateRuntime, &glib::MainContext) + 'static,
    ) {
        if std::env::var(SMOKE_ENV).is_err() {
            return;
        }
        let data_dir = smoke_data_dir(tag);
        let log = Rc::new(SmokeLog::default());
        let application = libadwaita::Application::new(
            Some(SMOKE_APP_ID),
            gtk::gio::ApplicationFlags::NON_UNIQUE,
        );
        {
            let log = Rc::clone(&log);
            let data_dir = data_dir.clone();
            application.connect_activate(move |app| {
                run_steps(app, &log, &data_dir, &check);
                app.quit();
            });
        }
        let _ignored = application.run_with_args(&[SMOKE_APP_NAME]);
        let problems = log.problems();
        let _ignored = std::fs::remove_dir_all(&data_dir);
        assert!(
            problems.is_empty(),
            "unavailable {tag} smoke problems: {problems:?}"
        );
    }

    fn run_steps(
        app: &libadwaita::Application,
        log: &Rc<SmokeLog>,
        data_dir: &Path,
        check: &impl Fn(&SmokeLog, &QuickTranslateRuntime, &glib::MainContext),
    ) {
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
        let runtime = QuickTranslateRuntime::new(
            Arc::clone(&core),
            bridge.runtime_handle(),
            ChordAvailability::X11,
            notice_sender,
        );
        let translator = TranslatorApp::new(Arc::clone(&core), Rc::clone(&bridge), app);
        attach_chord_notice(&context, notice_receiver, &translator);
        translator.window_present();
        pump_for(&context, Duration::from_millis(200));
        check(log, &runtime, &context);
        runtime.shutdown();
    }

    fn smoke_data_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        PathBuf::from(format!(
            "/tmp/translator-rn-gtkclose-unavailable-{tag}-{}-{nanos}",
            std::process::id()
        ))
    }
}
