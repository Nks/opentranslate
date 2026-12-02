use gtk::{Button, Label, Spinner};
use libadwaita::{ActionRow, ComboRow, PreferencesGroup, PreferencesPage, PreferencesWindow};

#[derive(Clone)]
pub enum FieldControls {
    Switch {
        row: ActionRow,
        switch: gtk::Switch,
    },
    Combo {
        combo: ComboRow,
        values: Vec<String>,
    },
    Spin {
        row: ActionRow,
        spin: gtk::SpinButton,
    },
    Text {
        row: ActionRow,
        entry: gtk::Entry,
    },
    FilePath {
        row: ActionRow,
        browse: Button,
        error_label: Label,
    },
}

pub struct FieldEntry {
    pub field_key: String,
    pub controls: FieldControls,
}

pub struct SecretControls {
    pub provider_id: String,
    pub field_key: String,
    pub row: ActionRow,
    pub entry: gtk::Entry,
    pub stored: Label,
    pub vault_note: Label,
}

pub struct ProviderControls {
    pub id: String,
    pub identity_group: PreferencesGroup,
    pub general_group: PreferencesGroup,
    pub credentials_group: PreferencesGroup,
    pub advanced_group: PreferencesGroup,
    pub test_group: PreferencesGroup,
    pub test_button: Button,
    pub test_spinner: Spinner,
    pub test_result: Label,
    pub fields: Vec<FieldEntry>,
    pub secrets: Vec<SecretControls>,
}

pub struct GeneralControls {
    pub page: PreferencesPage,
    pub read_only_label: Label,
    pub save_error_label: Label,
    pub theme_combo: ComboRow,
    pub debounce_spin: gtk::SpinButton,
    pub history_switch: gtk::Switch,
    pub retention_combo: ComboRow,
    pub tray_note_label: Label,
}

pub struct ShortcutsControls {
    pub page: PreferencesPage,
    pub read_only_label: Label,
    pub save_error_label: Label,
    pub recorder_row: ActionRow,
    pub recorder_button: Button,
    pub cancel_button: Button,
    pub clear_button: Button,
    pub enable_row: ActionRow,
    pub enabled_switch: gtk::Switch,
}

pub struct AdvancedControls {
    pub page: PreferencesPage,
    pub read_only_label: Label,
    pub save_error_label: Label,
    pub timeout_spin: gtk::SpinButton,
    pub reset_button: Button,
}

pub struct SettingsWidgets {
    pub window: PreferencesWindow,
    pub general: GeneralControls,
    pub providers_page: PreferencesPage,
    pub providers_read_only: Label,
    pub providers_save_error: Label,
    pub providers_empty_group: PreferencesGroup,
    pub providers: Vec<ProviderControls>,
    pub shortcuts: ShortcutsControls,
    pub advanced: AdvancedControls,
    #[cfg(test)]
    pub about_page: PreferencesPage,
}
