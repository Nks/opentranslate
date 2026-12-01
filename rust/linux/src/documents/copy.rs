pub const DOCUMENTS_TITLE: &str = "Documents";
pub const CAPABILITY_CHECKING: &str = "Checking provider capability...";
pub const CAPABILITY_FAILED: &str = "Unable to check document support";
pub const CAPABILITY_AVAILABLE_FALLBACK: &str = "Document translation available";
pub const CAPABILITY_UNSUPPORTED_FALLBACK: &str =
    "Document translation not supported by the active provider";
pub const CAPABILITY_ACCESSIBLE: &str = "Document capability";
pub const SUPPORTED_FORMATS_ACCESSIBLE: &str = "Supported formats";
pub const DROP_ZONE_ACCESSIBLE: &str = "Document drop zone";
pub const DROP_HINT: &str = "Drop a document here";
pub const DROP_DISABLED_HINT: &str = "Document translation is unavailable";
pub const SELECTED_DOCUMENT_ACCESSIBLE: &str = "Selected document";
pub const CHOOSE_LABEL: &str = "Choose file";
pub const CHOOSE_ANOTHER_LABEL: &str = "Choose another file";
pub const CHOOSE_ACCESSIBLE: &str = "Choose file";
pub const TRANSLATE_LABEL: &str = "Translate";
pub const TRANSLATE_ACCESSIBLE: &str = "Translate document";
pub const TRANSLATING_PROGRESS_ACCESSIBLE: &str = "Translating document";
pub const REASON_NO_FILE: &str = "Choose or drop a document first.";
pub const REASON_NO_TARGET: &str = "Select a target language.";
pub const FILES_WITHOUT_EXTENSION: &str = "files without an extension";
pub const RESULT_TITLE: &str = "Translation saved";
pub const RESULT_ACCESSIBLE: &str = "Translated document";
pub const SHOW_IN_FOLDER_LABEL: &str = "Show in folder";
pub const SHOW_IN_FOLDER_ACCESSIBLE: &str = "Show in folder";
pub const COPY_PATH_LABEL: &str = "Copy path";
pub const COPY_PATH_ACCESSIBLE: &str = "Copy output path";
pub const ERROR_CATEGORY_ACCESSIBLE: &str = "Error category";
pub const COPY_DETAILS_ACCESSIBLE: &str = "Copy error details";
pub const DROP_ONE_FILE: &str = "Drop exactly one file.";
pub const DROP_NOT_A_FILE: &str = "The dropped item is not a file. Drop a file from your computer.";
pub const FILTER_SUPPORTED: &str = "Supported documents";
pub const FILTER_ALL_FILES: &str = "All Files";

#[must_use]
pub fn translate_to(target_label: &str) -> String {
    format!("Translate to {target_label}")
}

#[must_use]
pub fn reason_bad_extension(extension: &str, formats: &[String]) -> String {
    let label = if extension.is_empty() {
        FILES_WITHOUT_EXTENSION.to_owned()
    } else {
        format!("{extension} files")
    };
    format!(
        "This provider does not accept {label}. Supported formats: {}",
        formats.join(", ")
    )
}

#[must_use]
pub fn status_line(file_name: &str, target_label: Option<&str>) -> String {
    match target_label {
        Some(label) => format!("Translating {file_name} to {label}\u{2026}"),
        None => format!("Translating {file_name} to the target language\u{2026}"),
    }
}
