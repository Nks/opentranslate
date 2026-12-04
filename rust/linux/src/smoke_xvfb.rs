const SMOKE_ENV: &str = "OPENTRANSLATE_SMOKE_DISPLAY";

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
