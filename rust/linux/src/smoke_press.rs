use std::thread;
use std::time::{Duration, Instant};

use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    ConnectionExt as _, KEY_PRESS_EVENT, KEY_RELEASE_EVENT, MOTION_NOTIFY_EVENT,
};
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use crate::quick_translate::key_table::{KEYSYM_CONTROL_L, KEYSYM_LOWER_W, keycode_for_keysym};

const SMOKE_ENV: &str = "OPENTRANSLATE_SMOKE_DISPLAY";
const FIND_BOUND: Duration = Duration::from_secs(4);

pub(crate) fn press_ctrl_w(wm_name: &str) -> Result<(), String> {
    press_control_key(wm_name, KEYSYM_LOWER_W)
}

pub(crate) fn press_control_key(wm_name: &str, keysym: u32) -> Result<(), String> {
    if !running_in_own_smoke_xvfb() {
        return Err(
            "smoke key injection refuses to run outside its own Xvfb (OPENTRANSLATE_SMOKE_DISPLAY must equal DISPLAY)"
                .to_owned(),
        );
    }
    let Ok((conn, screen)) = x11rb::connect(None) else {
        return Err("the smoke could not open an X connection".to_owned());
    };
    let Some((center, window)) = find_window(&conn, screen, wm_name.as_bytes()) else {
        return Err("the smoke window was not visible on the X tree".to_owned());
    };
    let Some(control) = keycode_for_keysym(&conn, KEYSYM_CONTROL_L) else {
        return Err("the smoke could not resolve the Control key code".to_owned());
    };
    let Some(letter) = keycode_for_keysym(&conn, keysym) else {
        return Err("the smoke could not resolve the chord key code".to_owned());
    };
    let root = conn.setup().roots[screen].root;
    if let Ok(cookie) =
        conn.xtest_fake_input(MOTION_NOTIFY_EVENT, 0, 0, root, center.0, center.1, 0)
    {
        let _ignored = cookie.check();
    }
    if let Err(error) =
        conn.set_input_focus(x11rb::protocol::xproto::InputFocus::NONE, window, 0u32)
    {
        return Err(format!("the smoke could not focus the window: {error}"));
    }
    let _ignored = conn.flush();
    if let Err(error) = conn.sync() {
        return Err(format!("the smoke X sync failed: {error}"));
    }
    thread::sleep(Duration::from_millis(300));
    tap(&conn, KEY_PRESS_EVENT, control);
    thread::sleep(Duration::from_millis(40));
    tap(&conn, KEY_PRESS_EVENT, letter);
    thread::sleep(Duration::from_millis(40));
    tap(&conn, KEY_RELEASE_EVENT, letter);
    thread::sleep(Duration::from_millis(40));
    tap(&conn, KEY_RELEASE_EVENT, control);
    let _ignored = conn.flush();
    Ok(())
}

pub(crate) fn running_in_own_smoke_xvfb() -> bool {
    let Some(display) = std::env::var("DISPLAY").ok() else {
        return false;
    };
    own_smoke_xvfb(
        Some(display.as_str()),
        std::env::var(SMOKE_ENV).ok().as_deref(),
    ) && xvfb_serves(&display)
}

fn own_smoke_xvfb(display: Option<&str>, smoke_display: Option<&str>) -> bool {
    display.is_some_and(|display| smoke_display == Some(display) && !display.is_empty())
}

fn xvfb_serves(display: &str) -> bool {
    let Some(number) = local_display_number(display) else {
        return false;
    };
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return false;
    };
    entries.flatten().any(|entry| {
        std::fs::read(entry.path().join("cmdline"))
            .is_ok_and(|cmdline| cmdline_serves_xvfb(&cmdline, number))
    })
}

fn local_display_number(display: &str) -> Option<u32> {
    let number = display.strip_prefix(':')?.split('.').next()?;
    number.parse().ok()
}

fn cmdline_serves_xvfb(cmdline: &[u8], number: u32) -> bool {
    let mut args = cmdline
        .split(|byte| *byte == 0)
        .filter(|arg| !arg.is_empty());
    let Some(binary) = args.next().and_then(|arg| std::str::from_utf8(arg).ok()) else {
        return false;
    };
    std::path::Path::new(binary)
        .file_name()
        .is_some_and(|name| name == "Xvfb")
        && args
            .filter_map(|arg| std::str::from_utf8(arg).ok())
            .any(|arg| local_display_number(arg) == Some(number))
}

fn tap(conn: &RustConnection, event_type: u8, keycode: u8) {
    if let Ok(cookie) = conn.xtest_fake_input(event_type, keycode, 0, 0, 0, 0, 0) {
        let _ignored = cookie.check();
    }
    let _ignored = conn.flush();
}

fn find_window(conn: &RustConnection, screen: usize, wm_name: &[u8]) -> Option<((i16, i16), u32)> {
    let root = conn.setup().roots[screen].root;
    let class_atom = conn
        .intern_atom(false, b"WM_CLASS")
        .ok()?
        .reply()
        .ok()?
        .atom;
    let deadline = Instant::now() + FIND_BOUND;
    loop {
        if let Ok(cookie) = conn.query_tree(root)
            && let Ok(tree) = cookie.reply()
        {
            for child in tree.children {
                let property = conn
                    .get_property(false, child, class_atom, x11rb::NONE, 0, 64)
                    .ok()
                    .and_then(|cookie| cookie.reply().ok());
                let Some(value) = property else {
                    continue;
                };
                if value
                    .value
                    .windows(wm_name.len())
                    .any(|part| part == wm_name)
                {
                    let mapped = conn
                        .get_window_attributes(child)
                        .ok()
                        .and_then(|cookie| cookie.reply().ok())
                        .is_some_and(|attributes| {
                            attributes.map_state == x11rb::protocol::xproto::MapState::VIEWABLE
                        });
                    if !mapped {
                        continue;
                    }
                    if let Some(geometry) = conn
                        .get_geometry(child)
                        .ok()
                        .and_then(|cookie| cookie.reply().ok())
                    {
                        let x = i32::from(geometry.x) + i32::from(geometry.width) / 2;
                        let y = i32::from(geometry.y) + i32::from(geometry.height) / 2;
                        let center = (i16::try_from(x).ok()?, i16::try_from(y).ok()?);
                        return Some((center, child));
                    }
                }
            }
        }
        if Instant::now() >= deadline {
            return None;
        }
        thread::sleep(Duration::from_millis(40));
    }
}

#[cfg(test)]
mod tests {
    use super::{cmdline_serves_xvfb, local_display_number, own_smoke_xvfb};

    #[test]
    fn injection_runs_only_when_display_is_the_smoke_xvfb() {
        assert!(
            own_smoke_xvfb(Some(":42"), Some(":42")),
            "the chord smoke guard OPENTRANSLATE_SMOKE_DISPLAY equals DISPLAY"
        );
    }

    #[test]
    fn an_xvfb_process_running_the_display_serves_the_guard() {
        assert!(cmdline_serves_xvfb(
            b"/usr/bin/Xvfb\x00:95\x00-screen\x000\x001024x768x24\x00-auth\x00/tmp/xauth",
            95
        ));
    }

    #[test]
    fn an_xvfb_running_another_display_does_not_serve_the_guard() {
        assert!(!cmdline_serves_xvfb(b"/usr/bin/Xvfb\x00:96", 95));
    }

    #[test]
    fn a_non_xvfb_server_never_serves_the_guard() {
        assert!(!cmdline_serves_xvfb(b"/usr/lib/xorg/Xorg\x00:95", 95));
        assert!(!cmdline_serves_xvfb(b"/usr/bin/Xephyr\x00:95", 95));
    }

    #[test]
    fn only_the_local_unix_display_form_names_an_own_xvfb() {
        assert_eq!(local_display_number(":42"), Some(42));
        assert_eq!(local_display_number(":42.0"), Some(42));
        assert_eq!(local_display_number("host.example:42"), None);
        assert_eq!(local_display_number("unix:42"), None);
    }

    #[test]
    fn injection_refuses_without_the_guard() {
        assert!(
            !own_smoke_xvfb(Some(":42"), None),
            "the smoke guard the other smokes use is absent"
        );
    }

    #[test]
    fn injection_refuses_an_ambient_display() {
        assert!(
            !own_smoke_xvfb(Some(":0"), Some(":42")),
            "DISPLAY is not the display the smoke guard names"
        );
    }

    #[test]
    fn injection_refuses_an_empty_display() {
        assert!(
            !own_smoke_xvfb(Some(""), Some("")),
            "an empty DISPLAY is no Xvfb at all"
        );
    }
}
