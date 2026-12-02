pub(crate) mod icon;
pub(crate) mod service;
pub(crate) mod state;

#[cfg(test)]
mod smoke;
#[cfg(test)]
mod smoke_dbus;
#[cfg(test)]
mod smoke_service;

pub use service::TrayService;
pub use state::TrayState;

pub const TRAY_TOOLTIP: &str = "OpenTranslate Desktop";
pub const MENU_OPEN_LABEL: &str = "Open OpenTranslate";
pub const MENU_QUICK_TRANSLATE_LABEL: &str = "Quick Translate";
pub const MENU_QUIT_LABEL: &str = "Quit";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayAction {
    Open,
    QuickTranslate,
    Quit,
}
