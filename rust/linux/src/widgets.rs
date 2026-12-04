use gtk::{Button, Label, Spinner, TextView};

use crate::picker::Picker;

pub struct HeaderWidgets {
    pub provider: Picker,
    pub source: Picker,
    pub swap: Button,
    pub target: Picker,
    pub history: Button,
    pub documents: Button,
    pub settings: Button,
}

pub struct InputWidgets {
    pub view: TextView,
    pub placeholder: Label,
    pub char_count: Label,
    pub clear: Button,
}

pub struct OutputWidgets {
    pub view: TextView,
    pub spinner: Spinner,
    pub provider_badge: Label,
    pub copy: Button,
    pub copied: Button,
}

pub struct EmptyProviderWidgets {
    pub container: libadwaita::StatusPage,
    pub open_settings: gtk::Button,
}

pub struct EmptyCatalogWidgets {
    pub container: libadwaita::StatusPage,
    pub open_settings: gtk::Button,
}

pub struct UnavailableWidgets {
    pub container: libadwaita::StatusPage,
    pub open_settings: gtk::Button,
}

pub struct BannerWidgets {
    pub container: gtk::Box,
    pub text: Label,
    pub dismiss: Button,
}

pub struct StatusWidgets {
    pub container: gtk::Box,
    pub spinner: Spinner,
    pub error: Label,
    pub details: gtk::Expander,
    pub retry: Button,
    pub ready: Label,
    pub detail: Label,
    pub copy_detail: Button,
}

pub struct TranslatorWidgets {
    pub window: gtk::ApplicationWindow,
    pub toasts: libadwaita::ToastOverlay,
    pub header: HeaderWidgets,
    pub panes: gtk::Box,
    pub input: InputWidgets,
    pub output: OutputWidgets,
    pub empty: EmptyProviderWidgets,
    pub empty_catalog: EmptyCatalogWidgets,
    pub unavailable: UnavailableWidgets,
    pub banner: BannerWidgets,
    pub status: StatusWidgets,
}
