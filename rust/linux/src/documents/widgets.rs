use crate::picker::Picker;
use crate::widgets::BannerWidgets;
use gtk::{Box, Button, Label, Spinner};
use libadwaita::{StatusPage, ToastOverlay};

pub struct DocumentsHeaderWidgets {
    pub provider: Picker,
    pub source: Picker,
    pub target: Picker,
}

pub struct CapabilityWidgets {
    pub container: Box,
    pub spinner: Spinner,
    pub checking_label: Label,
    pub message_label: Label,
    pub formats_box: Box,
    pub unavailable_page: StatusPage,
}

pub struct DropZoneWidgets {
    pub container: Box,
    pub hint: Label,
    pub file_name: Label,
    pub choose: Button,
}

pub struct ActionWidgets {
    pub container: Box,
    pub button: Button,
    pub spinner: Spinner,
    pub status_label: Label,
    pub reason_label: Label,
}

pub struct ResultWidgets {
    pub container: Box,
    pub path_label: Label,
    pub reveal: Button,
    pub copy: Button,
    pub copied: Button,
}

pub struct ErrorWidgets {
    pub root: Box,
    pub short_label: Label,
    pub category_label: Label,
    pub dismiss: Button,
    pub toggle_show: Button,
    pub toggle_hide: Button,
    pub detail_panel: Box,
    pub detail_label: Label,
    pub copy_detail: Button,
}

pub struct DocumentsWidgets {
    pub window: libadwaita::ApplicationWindow,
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
