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
    pub hint_row: ActionRow,
    pub hint_choose: Button,
    pub row: ActionRow,
    pub choose: Button,
}

pub struct ActionWidgets {
    pub container: Box,
    pub button: Button,
    pub target_label: Label,
    pub spinner: Spinner,
    pub status_label: Label,
    pub reason_label: Label,
}

pub struct ResultWidgets {
    pub group: PreferencesGroup,
    pub row: ActionRow,
    pub reveal: Button,
    pub copy: Button,
}

pub struct ErrorWidgets {
    pub root: Box,
    pub short_label: Label,
    pub category_value: Label,
    pub dismiss: Button,
    pub details: gtk::Expander,
    pub detail_value: Label,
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
