#[cfg(test)]
mod chord_smoke {
    use std::path::{Path, PathBuf};
    use std::rc::Rc;
    use std::sync::Arc;
    use std::thread;
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    use gtk::prelude::*;

    use opentranslate_core::deps::{PathDataDir, TokioSleeper};
    use opentranslate_core::settings::SettingsPlatform;
    use opentranslate_core::{Clock, Core, CoreDeps, SecretsVault};
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::KEY_PRESS_EVENT;
    use x11rb::protocol::xproto::KEY_RELEASE_EVENT;
    use x11rb::protocol::xtest::ConnectionExt as _;

    use crate::bridge::AsyncBridge;
    use crate::controller::TranslatorApp;
    use crate::deps::{SystemClock, UuidV4Source};
    use crate::quick_translate::availability::availability_at_startup;
    use crate::quick_translate::clipboard::{attach_clipboard_reader, default_clipboard};
    use crate::quick_translate::key_table::KEYSYM_CONTROL_L;
    use crate::quick_translate::key_table::KEYSYM_LOWER_C;
    use crate::quick_translate::key_table::keycode_for_keysym;
    use crate::quick_translate::observer::server_supports_record;
    use crate::quick_translate::{ChordShortcutEvents, QuickTranslateRuntime};
    use crate::smoke_support::SmokeLog;

    const SMOKE_ENV: &str = "OPENTRANSLATE_SMOKE_DISPLAY";
    const SMOKE_ACCEL: &str = "CommandOrControl+C+C";
    const SMOKE_TEXT: &str = "chord smoke clipboard text";
    const SMOKE_TEXT_SECOND: &str = "chord smoke restart pass text";
    const SETTLE_DEADLINE: Duration = Duration::from_secs(8);

    fn smoke_data_dir() -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        PathBuf::from(format!(
            "/tmp/translator-rn-gtkqt-chord-smoke-{}-{nanos}",
            std::process::id()
        ))
    }

    #[test]
    fn x11_chord_double_tap_fills_the_source_input() {
        if std::env::var(SMOKE_ENV).is_err() {
            return;
        }
        assert!(
            crate::smoke_press::running_in_own_smoke_xvfb(),
            "smoke key injection refuses to run outside its own Xvfb (OPENTRANSLATE_SMOKE_DISPLAY must equal DISPLAY)"
        );
        let data_dir = smoke_data_dir();
        let log = Rc::new(SmokeLog::default());
        let application = libadwaita::Application::new(
            Some("com.opentranslate.desktop.smoke.translator.rn.gtkqt.chord"),
            gtk::gio::ApplicationFlags::NON_UNIQUE,
        );
        {
            let log = Rc::clone(&log);
            let data_dir = data_dir.clone();
            application.connect_activate(move |app| {
                run_steps(app, &log, &data_dir);
            });
        }
        let _ignored = application.run_with_args(&["opentranslate-linux-smoke"]);
        let problems = log.problems();
        let _ignored = std::fs::remove_dir_all(&data_dir);
        assert!(problems.is_empty(), "chord smoke problems: {problems:?}");
    }

    fn run_steps(app: &libadwaita::Application, log: &Rc<SmokeLog>, data_dir: &Path) {
        if libadwaita::init().is_err() {
            log.check(false, "libadwaita init failed");
            app.quit();
            return;
        }
        if std::fs::create_dir_all(data_dir).is_err() {
            log.check(false, "smoke temp dir could not be created");
            app.quit();
            return;
        }
        let availability = availability_at_startup();
        log.check(
            availability.observer_can_run(),
            "the Xvfb session presents an X11 GDK display to the observer",
        );
        let chord_events = Arc::new(ChordShortcutEvents::new());
        let clock: Arc<dyn Clock> = Arc::new(SystemClock);
        let vault = SecretsVault::in_memory(data_dir, Arc::clone(&clock), None);
        let core = match Core::new(CoreDeps {
            clock,
            ids: Arc::new(UuidV4Source::default()),
            data_dir: Arc::new(PathDataDir::new(data_dir)),
            vault,
            platform: SettingsPlatform::Linux,
            events: chord_events.clone(),
            sleeper: Arc::new(TokioSleeper),
        }) {
            Ok(core) => Arc::new(core),
            Err(error) => {
                log.check(
                    false,
                    &format!("smoke core build failed: {}", error.category_id()),
                );
                app.quit();
                return;
            }
        };
        let bridge = match AsyncBridge::new(&glib::MainContext::default()) {
            Ok(bridge) => Rc::new(bridge),
            Err(message) => {
                log.check(false, &format!("smoke async bridge failed: {message}"));
                app.quit();
                return;
            }
        };
        let (notice_sender, notice_receiver) = crate::quick_translate::notices::notice_channel();
        let runtime = Arc::new(QuickTranslateRuntime::new(
            Arc::clone(&core),
            bridge.runtime_handle(),
            availability,
            notice_sender,
        ));
        if chord_events.attach(Arc::clone(&runtime)).is_err() {
            log.check(false, "smoke chord events attached twice");
            app.quit();
            return;
        }
        let translator = TranslatorApp::new(Arc::clone(&core), Rc::clone(&bridge), app);
        crate::quick_translate::notices::attach_chord_notice(
            &glib::MainContext::default(),
            notice_receiver,
            &translator,
        );
        wire_quick_translate(&core, &translator);
        log.check(
            server_supports_record(),
            "Xvfb provides the RECORD extension",
        );
        let instant_stop_clock = Instant::now();
        runtime.apply(SMOKE_ACCEL, true);
        runtime.apply(SMOKE_ACCEL, false);
        log.check(
            instant_stop_clock.elapsed() < Duration::from_secs(2),
            "start then immediate stop finishes within the grace bound",
        );
        runtime.apply(SMOKE_ACCEL, true);
        set_smoke_clipboard(SMOKE_TEXT, log);
        let first_pass = run_chord_pass(&translator, SMOKE_TEXT);
        log.check(first_pass, "the first chord pass filled the source input");
        runtime.apply(SMOKE_ACCEL, false);
        runtime.apply(SMOKE_ACCEL, true);
        set_smoke_clipboard(SMOKE_TEXT_SECOND, log);
        let second_pass = run_chord_pass(&translator, SMOKE_TEXT_SECOND);
        log.check(
            second_pass,
            "the chord still works after the observer was stopped and restarted",
        );
        runtime.shutdown();
        log.check(
            source_text(&translator) == SMOKE_TEXT_SECOND,
            "the source input holds the second clipboard text",
        );
        drop(translator);
        app.quit();
    }

    fn run_chord_pass(translator: &Rc<TranslatorApp>, expected: &str) -> bool {
        let synth = thread::spawn(synthesize_double_tap);
        let settled = wait_for_text(translator, expected);
        synth.join().unwrap_or_default();
        settled
    }

    fn wire_quick_translate(core: &Arc<Core>, translator: &Rc<TranslatorApp>) {
        let (clipboard, clipboard_reads) = default_clipboard();
        core.set_clipboard(Arc::new(clipboard));
        attach_clipboard_reader(&glib::MainContext::default(), clipboard_reads);
        let (events, texts) = crate::quick_translate::delivery_channel();
        core.set_quick_translate_events(Arc::new(events));
        crate::quick_translate::attach_text_delivery(&glib::MainContext::default(), texts, {
            let app_for_delivery = Rc::clone(translator);
            move |text: String| {
                app_for_delivery.window_present();
                app_for_delivery.widgets.input.view.buffer().set_text(&text);
                app_for_delivery.focus_input();
            }
        });
    }

    fn source_text(translator: &Rc<TranslatorApp>) -> String {
        let buffer = translator.widgets.input.view.buffer();
        buffer
            .text(&buffer.start_iter(), &buffer.end_iter(), false)
            .to_string()
    }

    fn set_smoke_clipboard(text: &str, log: &Rc<SmokeLog>) {
        let Some(display) = gtk::gdk::Display::default() else {
            log.check(false, "no GDK display for the clipboard");
            return;
        };
        display.clipboard().set_text(text);
    }

    fn synthesize_double_tap() {
        let Ok((conn, _screen)) = x11rb::connect(None) else {
            return;
        };
        let Some(control_keycode) = keycode_for_keysym(&conn, KEYSYM_CONTROL_L) else {
            return;
        };
        let Some(c_keycode) = keycode_for_keysym(&conn, KEYSYM_LOWER_C) else {
            return;
        };
        for _tap in 0..2 {
            tap_key(&conn, KEY_PRESS_EVENT, control_keycode);
            thread::sleep(Duration::from_millis(40));
            tap_key(&conn, KEY_PRESS_EVENT, c_keycode);
            thread::sleep(Duration::from_millis(40));
            tap_key(&conn, KEY_RELEASE_EVENT, c_keycode);
            thread::sleep(Duration::from_millis(40));
            tap_key(&conn, KEY_RELEASE_EVENT, control_keycode);
            thread::sleep(Duration::from_millis(160));
        }
    }

    fn tap_key(conn: &x11rb::rust_connection::RustConnection, event_type: u8, keycode: u8) {
        if let Ok(cookie) = conn.xtest_fake_input(event_type, keycode, 0, 0, 0, 0, 0) {
            let _ignored = cookie.check();
        }
        let _ignored = conn.flush();
    }

    fn wait_for_text(translator: &Rc<TranslatorApp>, expected: &str) -> bool {
        let context = glib::MainContext::default();
        let deadline = Instant::now() + SETTLE_DEADLINE;
        while Instant::now() < deadline {
            if source_text(translator) == expected {
                return true;
            }
            if context.pending() {
                let _ignored = context.iteration(false);
            } else {
                thread::sleep(Duration::from_millis(20));
            }
        }
        source_text(translator) == expected
    }
}
