use crate::picker::Picker;
use crate::widgets::BannerWidgets;
use gtk::{Box, Button, Label, Spinner};
use libadwaita::{ActionRow, PreferencesGroup, StatusPage, ToastOverlay};

pub struct DocumentsHeaderWidgets {
    pub provider: Picker,
    pub source: Picker,
    pub target: Picker,
}

pub struct CapabilityWidgets {
    pub container: Box,
    pub group: PreferencesGroup,
    pub checking_row: Box,
    pub spinner: Spinner,
    pub checking_label: Label,
    pub formats_box: Box,
    pub unavailable_page: StatusPage,
}

pub struct DropZoneWidgets {
    pub group: PreferencesGroup,
    pub row: ActionRow,
    pub choose: Button,
    pub name_source: Label,
}

pub struct ActionWidgets {
    pub container: Box,
    pub button: Button,
    pub spinner: Spinner,
    pub status_label: Label,
    #[cfg_attr(not(test), allow(dead_code))]
    pub status_label_source: glib::WeakRef<Label>,
    pub reason_label: Label,
}

pub struct ResultWidgets {
    pub group: PreferencesGroup,
    pub row: ActionRow,
    pub reveal: Button,
    pub copy: Button,
    pub copied: Button,
}

pub struct ErrorWidgets {
    pub root: Box,
    pub short_label: Label,
    pub category_label: Label,
    #[cfg_attr(not(test), allow(dead_code))]
    pub category_label_source: glib::WeakRef<Label>,
    pub dismiss: Button,
    pub toggle_show: Button,
    pub toggle_hide: Button,
    pub detail_panel: Box,
    pub detail_label: Label,
    #[cfg_attr(not(test), allow(dead_code))]
    pub detail_label_source: glib::WeakRef<Label>,
    pub copy_detail: Button,
}

pub struct DocumentsWidgets {
    pub window: gtk::ApplicationWindow,
    pub toasts: ToastOverlay,
    pub header: DocumentsHeaderWidgets,
    pub workspace: Box,
    pub empty_page: StatusPage,
    pub open_settings: Button,
    pub banner: BannerWidgets,
    pub capability: CapabilityWidgets,
    pub drop_zone: DropZoneWidgets,
    pub action: ActionWidgets,
    pub result: ResultWidgets,
    pub error: ErrorWidgets,
}
