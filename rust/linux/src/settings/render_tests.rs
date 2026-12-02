use libadwaita::prelude::*;

use super::render_field;
use crate::a11y::{named_action_row, named_icon_button};
use crate::settings::copy;
use crate::settings::view::{ControlSnapshot, FieldSnapshot};
use crate::settings::widgets::{FieldControls, FieldEntry};

const SMOKE_ENV: &str = "OPENTRANSLATE_SMOKE_DISPLAY";
const FIELD_LABEL: &str = "Service account credentials (JSON file)";

fn file_path_entry() -> FieldEntry {
    FieldEntry {
        field_key: "credentialsFile".to_owned(),
        controls: FieldControls::FilePath {
            row: named_action_row(FIELD_LABEL, FIELD_LABEL),
            browse: named_icon_button("document-open-symbolic", copy::BROWSE_LABEL),
            error_label: gtk::Label::new(None),
        },
    }
}

fn snapshot(text: &str) -> FieldSnapshot {
    FieldSnapshot {
        form_key: "google.credentialsFile".to_owned(),
        visible: true,
        control: ControlSnapshot::FilePath {
            text: text.to_owned(),
            browse_enabled: true,
            error: None,
        },
    }
}

#[test]
fn credentials_subtitle_follows_the_value_including_a_cleared_path() {
    if std::env::var(SMOKE_ENV).is_err() {
        return;
    }
    gtk::init().expect("display available for the render check");
    let entry = file_path_entry();
    let FieldControls::FilePath { row, .. } = &entry.controls else {
        return;
    };
    render_field(&entry, &snapshot("/secrets/service-account.json"));
    assert_eq!(
        row.subtitle().as_deref(),
        Some("/secrets/service-account.json")
    );
    render_field(&entry, &snapshot(""));
    assert_eq!(row.subtitle().as_deref(), Some(copy::NO_FILE_SELECTED));
}
