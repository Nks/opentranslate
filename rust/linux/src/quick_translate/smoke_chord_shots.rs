#[cfg(test)]
mod chord_dialog_shot_smoke {
    use std::path::{Path, PathBuf};
    use std::rc::Rc;
    use std::sync::Arc;
    use std::thread;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use gtk::prelude::*;
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{KEY_PRESS_EVENT, KEY_RELEASE_EVENT};
    use x11rb::protocol::xtest::ConnectionExt as _;

    use crate::bridge::AsyncBridge;
    use crate::capture::capture_window;
    use crate::controller::TranslatorApp;
    use crate::copy;
    use crate::quick_translate::QuickTranslateRuntime;
    use crate::quick_translate::availability::ChordAvailability;
    use crate::quick_translate::key_table::keycode_for_keysym;
    use crate::quick_translate::notices::{attach_chord_notice, notice_channel};
    use crate::smoke_support::{
        SmokeLog, build_core, pump_for, settle, toplevel_button, toplevel_contains_text,
        toplevels_containing_text,
    };

    const SHOTS_ENV: &str = "OPENTRANSLATE_SHOTS_DIR";
    const WORKING_ACCELERATOR: &str = "CommandOrControl+C+C";
    const REJECTED_ACCELERATOR: &str = "Alt+Shift+C+C";
    const KEYSYM_ESCAPE: u32 = 0xff1b;
    const KEYSYM_RETURN: u32 = 0xff0d;
    const SETTLE_BOUND: Duration = Duration::from_secs(8);

    struct DialogCase {
        file: &'static str,
        message: &'static str,
        title: &'static str,
        keysym: u32,
        key_name: &'static str,
    }

    const UNAVAILABLE_CASE: DialogCase = DialogCase {
        file: "chord-unavailable.png",
        message: copy::QT_UNAVAILABLE_MESSAGE,
        title: copy::QT_UNAVAILABLE_TITLE,
        keysym: KEYSYM_ESCAPE,
        key_name: "Escape",
    };

    const NOT_APPLIED_CASE: DialogCase = DialogCase {
        file: "chord-not-applied.png",
        message: copy::QT_NOT_APPLIED_MESSAGE,
        title: copy::QT_NOT_APPLIED_TITLE,
        keysym: KEYSYM_RETURN,
        key_name: "Enter",
    };

    #[test]
    #[ignore = "shows both chord failure dialogs under Xvfb, reports where the OK button sits, tries Escape and Enter, and writes PNGs; run it explicitly with OPENTRANSLATE_SHOTS_DIR"]
    fn captures_both_chord_failure_dialogs() {
        let Some(dir) = std::env::var_os(SHOTS_ENV).map(PathBuf::from) else {
            return;
        };
        let data_dir = smoke_data_dir();
        let log = Rc::new(SmokeLog::default());
        let application = libadwaita::Application::new(
            Some("com.opentranslate.desktop.smoke.translator.rn.gtkclose.chordshots"),
            gtk::gio::ApplicationFlags::NON_UNIQUE,
        );
        {
            let log = Rc::clone(&log);
            let data_dir = data_dir.clone();
            application.connect_activate(move |app| {
                run_steps(app, &log, &data_dir, &dir);
            });
        }
        let _ignored = application.run_with_args(&["opentranslate-linux-smoke-chordshots"]);
        let problems = log.problems();
        let _ignored = std::fs::remove_dir_all(&data_dir);
        assert!(
            problems.is_empty(),
            "chord dialog shot problems: {problems:?}"
        );
    }

    fn run_steps(app: &libadwaita::Application, log: &Rc<SmokeLog>, data_dir: &Path, dir: &Path) {
        if !crate::smoke_press::running_in_own_smoke_xvfb() {
            log.check(
                false,
                "the chord dialog shots inject keys only in their own Xvfb",
            );
            app.quit();
            return;
        }
        report_server_vendor();
        let Some(core) = build_core(log, data_dir) else {
            app.quit();
            return;
        };
        let context = glib::MainContext::default();
        let bridge = match AsyncBridge::new(&context) {
            Ok(bridge) => Rc::new(bridge),
            Err(message) => {
                log.check(false, &format!("smoke async bridge failed: {message}"));
                app.quit();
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
        pump_for(&context, Duration::from_millis(200));
        runtime.apply(REJECTED_ACCELERATOR, true);
        show_describe_capture_and_dismiss(log, &context, dir, &UNAVAILABLE_CASE);
        runtime.apply(WORKING_ACCELERATOR, true);
        runtime.apply(REJECTED_ACCELERATOR, true);
        show_describe_capture_and_dismiss(log, &context, dir, &NOT_APPLIED_CASE);
        runtime.shutdown();
        app.quit();
    }

    fn report_server_vendor() {
        if let Ok((conn, _screen)) = x11rb::connect(None) {
            eprintln!(
                "the connected X server vendor is {:?}",
                String::from_utf8_lossy(&conn.setup().vendor)
            );
        }
    }

    fn show_describe_capture_and_dismiss(
        log: &Rc<SmokeLog>,
        context: &glib::MainContext,
        dir: &Path,
        case: &DialogCase,
    ) {
        let (message, title) = (case.message, case.title);
        let shown = settle(context, SETTLE_BOUND, || toplevel_contains_text(message));
        if !shown {
            log.check(false, &format!("the {title} dialog did not appear"));
            return;
        }
        let Some(dialog) = dialog_window(message) else {
            log.check(
                false,
                &format!("the {title} dialog is not a visible window"),
            );
            return;
        };
        dialog.present();
        pump_for(context, Duration::from_millis(300));
        describe_ok_placement(log, &dialog, message, title);
        match capture_window(&dialog, &dir.join(case.file)) {
            Ok(()) => eprintln!("wrote {}", dir.join(case.file).display()),
            Err(error) => log.check(false, &format!("{}: {error}", case.file)),
        }
        press_key(log, case.keysym);
        let dismissed = settle(context, SETTLE_BOUND, || dialog_window(message).is_none());
        log.check(
            dismissed,
            &format!("{} key dismisses the {title} dialog", case.key_name),
        );
        if !dismissed {
            if let Some(ok) = toplevel_button(message, copy::DIALOG_OK_LABEL) {
                ok.emit_by_name::<()>("clicked", &[]);
            }
            pump_for(context, Duration::from_millis(300));
        }
    }

    fn dialog_window(message: &str) -> Option<gtk::Window> {
        let dialog = toplevels_containing_text(message)
            .into_iter()
            .find_map(|widget| widget.downcast::<gtk::MessageDialog>().ok())?;
        Some(dialog.upcast())
    }

    fn describe_ok_placement(log: &SmokeLog, dialog: &gtk::Window, message: &str, title: &str) {
        let headerbar = dialog.titlebar();
        let Some(ok) = toplevel_button(message, copy::DIALOG_OK_LABEL) else {
            log.check(false, &format!("the {title} dialog carries an OK button"));
            return;
        };
        let headerbar_present = headerbar.is_some();
        let ok_in_titlebar = headerbar
            .as_ref()
            .is_some_and(|bar| descendant_of(&ok, bar));
        log.check(
            !headerbar_present,
            &format!("the {title} dialog answers below the body, not in a title bar"),
        );
        log.check(
            !ok_in_titlebar,
            &format!("the {title} dialog keeps its OK button out of any title bar"),
        );
        let window_allocation = dialog.allocation();
        let ok_bounds = ok.compute_bounds(dialog);
        let heading = find_label_in(dialog.as_ref(), title);
        let heading_bounds = heading.and_then(|heading| heading.compute_bounds(dialog));
        if let (Some(ok_bounds), Some(heading_bounds)) = (ok_bounds, heading_bounds) {
            let ok_top = f64::from(ok_bounds.y());
            let ok_bottom = ok_top + f64::from(ok_bounds.height());
            let heading_bottom = f64::from(heading_bounds.y()) + f64::from(heading_bounds.height());
            log.check(
                ok_top > heading_bottom,
                &format!("the {title} dialog's OK button sits below its heading"),
            );
            log.check(
                ok_bottom >= f64::from(window_allocation.height()) - 60.0,
                &format!("the {title} dialog's OK button stays at the bottom of the dialog"),
            );
        } else {
            log.check(
                false,
                &format!("the {title} dialog's heading and OK button are measurable"),
            );
        }
        eprintln!(
            "placement of {title}: titlebar={headerbar_present} ok_in_titlebar={ok_in_titlebar} ok=({},{},{}x{:.0}) window={}x{}",
            ok_bounds.map_or(0.0, |bounds| bounds.x()),
            ok_bounds.map_or(0.0, |bounds| bounds.y()),
            ok_bounds.map_or(0.0, |bounds| bounds.width()),
            ok_bounds.map_or(0.0, |bounds| bounds.height()),
            window_allocation.width(),
            window_allocation.height()
        );
    }

    fn find_label_in(widget: &gtk::Widget, title: &str) -> Option<gtk::Label> {
        if let Some(label) = widget.downcast_ref::<gtk::Label>()
            && label.text().as_str() == title
        {
            return Some(label.clone());
        }
        let mut child = widget.first_child();
        while let Some(node) = child {
            if let Some(label) = find_label_in(&node, title) {
                return Some(label);
            }
            child = node.next_sibling();
        }
        None
    }

    fn descendant_of(widget: &impl IsA<gtk::Widget>, ancestor: &gtk::Widget) -> bool {
        let mut parent = widget.as_ref().parent();
        while let Some(node) = parent {
            if node == *ancestor {
                return true;
            }
            parent = node.parent();
        }
        false
    }

    fn press_key(log: &SmokeLog, keysym: u32) {
        let Ok((conn, _screen)) = x11rb::connect(None) else {
            log.check(
                false,
                "the chord dialog shots could not open an X connection",
            );
            return;
        };
        let Some(keycode) = keycode_for_keysym(&conn, keysym) else {
            log.check(
                false,
                "the chord dialog shots could not resolve the key code",
            );
            return;
        };
        for event_type in [KEY_PRESS_EVENT, KEY_RELEASE_EVENT] {
            if let Ok(cookie) = conn.xtest_fake_input(event_type, keycode, 0, 0, 0, 0, 0) {
                let _ignored = cookie.check();
            }
            let _ignored = conn.flush();
            thread::sleep(Duration::from_millis(40));
        }
    }

    fn smoke_data_dir() -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        PathBuf::from(format!(
            "/tmp/translator-rn-gtkclose-chordshots-{}-{nanos}",
            std::process::id()
        ))
    }
}
