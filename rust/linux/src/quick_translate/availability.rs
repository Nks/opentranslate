use gtk::gdk::prelude::*;

use crate::settings::copy;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GdkDisplayKind {
    X11,
    Wayland,
    Other,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ChordAvailability {
    X11,
    NoX11Session { session: String },
    XServerWithoutRecord,
}

#[must_use]
pub fn display_kind_of(gdk_display: &gtk::gdk::Display) -> GdkDisplayKind {
    let type_name = gdk_display.type_().name();
    if type_name == "GdkX11Display" {
        return GdkDisplayKind::X11;
    }
    if type_name == "GdkWaylandDisplay" {
        return GdkDisplayKind::Wayland;
    }
    GdkDisplayKind::Other
}

#[must_use]
pub fn decide_availability(
    display_kind: GdkDisplayKind,
    server_has_record: bool,
    session_type: Option<&str>,
) -> ChordAvailability {
    if display_kind == GdkDisplayKind::X11 {
        if server_has_record {
            return ChordAvailability::X11;
        }
        return ChordAvailability::XServerWithoutRecord;
    }
    ChordAvailability::NoX11Session {
        session: session_label(display_kind, session_type),
    }
}

fn session_label(display_kind: GdkDisplayKind, session_type: Option<&str>) -> String {
    if let Some(value) = session_type.filter(|value| !value.is_empty()) {
        return normalize_session_name(value);
    }
    match display_kind {
        GdkDisplayKind::Wayland => "Wayland".to_owned(),
        GdkDisplayKind::X11 | GdkDisplayKind::Other => "unknown".to_owned(),
    }
}

fn normalize_session_name(value: &str) -> String {
    if value.eq_ignore_ascii_case("wayland") {
        return "Wayland".to_owned();
    }
    if value.eq_ignore_ascii_case("x11") {
        return "X11".to_owned();
    }
    value.to_owned()
}

#[must_use]
pub fn availability_at_startup() -> ChordAvailability {
    let display_kind = gtk::gdk::Display::default()
        .as_ref()
        .map_or(GdkDisplayKind::Other, display_kind_of);
    let server_has_record =
        display_kind == GdkDisplayKind::X11 && super::observer::server_supports_record();
    let session_type = std::env::var("XDG_SESSION_TYPE")
        .ok()
        .filter(|value| !value.is_empty());
    decide_availability(display_kind, server_has_record, session_type.as_deref())
}

impl ChordAvailability {
    #[must_use]
    pub fn observer_can_run(&self) -> bool {
        matches!(self, Self::X11)
    }

    #[must_use]
    pub fn unavailable_note(&self) -> Option<String> {
        match self {
            Self::X11 => None,
            Self::NoX11Session { session } => Some(copy::chord_unavailable_session_note(session)),
            Self::XServerWithoutRecord => Some(copy::chord_unavailable_record_note()),
        }
    }
}

#[cfg(test)]
#[path = "availability_tests.rs"]
mod tests;
