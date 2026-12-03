use std::path::Path;

use serde::Serialize;

use crate::error::CoreError;

const UNREADABLE_APP_TEXT: &str = "Settings can't be saved: the settings file could not be read.";
const NEWER_APP_TEXT: &str =
    "Settings can't be saved: they were written by a newer version of OpenTranslate.";

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum SettingsWriteReason {
    Unreadable,
    NewerVersion,
}

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SettingsWriteBlock {
    pub reason: SettingsWriteReason,
    pub path: String,
    pub detail: String,
}

#[must_use]
pub(crate) fn unreadable_block(path: &Path, err: &std::io::Error) -> SettingsWriteBlock {
    let path_text = path.to_string_lossy().into_owned();
    let detail = format!("{path_text}: {}", io_error_label(err));
    SettingsWriteBlock {
        reason: SettingsWriteReason::Unreadable,
        path: path_text,
        detail,
    }
}

#[must_use]
pub(crate) fn newer_version_block(path: &Path, version: f64) -> SettingsWriteBlock {
    SettingsWriteBlock {
        reason: SettingsWriteReason::NewerVersion,
        path: path.to_string_lossy().into_owned(),
        detail: format!("schemaVersion {version}"),
    }
}

#[must_use]
pub fn block_texts(block: &SettingsWriteBlock) -> (&'static str, String) {
    let app_text = match block.reason {
        SettingsWriteReason::Unreadable => UNREADABLE_APP_TEXT,
        SettingsWriteReason::NewerVersion => NEWER_APP_TEXT,
    };
    (app_text, format!("{} {}", app_text, block.detail))
}

pub(crate) fn block_error(block: &SettingsWriteBlock) -> CoreError {
    let (_app_text, message) = block_texts(block);
    CoreError::settings_read_only(message)
}

fn io_error_label(err: &std::io::Error) -> String {
    let kind = format!("{:?}", err.kind());
    match err.raw_os_error() {
        Some(code) if kind == "Uncategorized" => code.to_string(),
        _ => kind,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        SettingsWriteReason, block_error, block_texts, io_error_label, newer_version_block,
        unreadable_block,
    };
    use crate::error::CoreError;
    use std::io::Error as IoError;
    use std::io::ErrorKind;
    use std::path::Path;

    #[test]
    fn block_errors_are_read_only_with_the_pinned_message_text() {
        let unreadable = unreadable_block(
            Path::new("/data/settings.json"),
            &IoError::from_raw_os_error(13),
        );
        assert_eq!(unreadable.reason, SettingsWriteReason::Unreadable);
        assert_eq!(unreadable.path, "/data/settings.json");
        assert_eq!(unreadable.detail, "/data/settings.json: PermissionDenied");
        let error = block_error(&unreadable);
        assert!(
            matches!(error, CoreError::SettingsReadOnly { .. }),
            "read-only blocks must answer the read-only variant"
        );
        assert_eq!(
            error.message(),
            "Settings can't be saved: the settings file could not be read. \
             /data/settings.json: PermissionDenied"
        );
        let newer = newer_version_block(Path::new("/data/settings.json"), 2.0);
        assert_eq!(newer.detail, "schemaVersion 2");
        let error = block_error(&newer);
        assert!(matches!(error, CoreError::SettingsReadOnly { .. }));
        assert_eq!(
            error.message(),
            "Settings can't be saved: they were written by a newer version of OpenTranslate. \
             schemaVersion 2"
        );
    }

    #[test]
    fn block_texts_join_the_pinned_app_text_and_the_detail_once() {
        let newer = newer_version_block(Path::new("/data/settings.json"), 2.5);
        let (app_text, message) = block_texts(&newer);
        assert_eq!(
            app_text,
            "Settings can't be saved: they were written by a newer version of OpenTranslate."
        );
        assert_eq!(
            message,
            "Settings can't be saved: they were written by a newer version of OpenTranslate. \
             schemaVersion 2.5"
        );
    }

    #[test]
    fn fractional_versions_print_their_whole_and_fraction() {
        let newer = newer_version_block(Path::new("/data/settings.json"), 2.5);
        assert_eq!(newer.detail, "schemaVersion 2.5");
    }

    #[test]
    fn unknown_io_errors_label_by_raw_code() {
        let coded = IoError::from_raw_os_error(316);
        assert_eq!(io_error_label(&coded), "316");
        let plain = IoError::from(ErrorKind::Other);
        assert_eq!(io_error_label(&plain), "Other");
    }
}
