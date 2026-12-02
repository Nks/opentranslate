use opentranslate_core::FormattedError;
use opentranslate_core::types::documents::{
    DocumentAutoLanguage, DocumentExplicitLanguage, DocumentPickResponse, DocumentSourceLanguage,
    DocumentStatus, DocumentTranslateRequest,
};
use opentranslate_core::types::languages::Language;
use opentranslate_core::types::translation::SourceLanguageSelection;

use super::copy;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DroppedItem {
    File(String),
    NotAFile,
}

#[derive(Clone, Debug)]
#[allow(clippy::struct_excessive_bools)]
pub struct DocumentsState {
    pub checking: bool,
    pub status: Option<DocumentStatus>,
    pub status_error: Option<FormattedError>,
    pub selection: Option<DocumentPickResponse>,
    pub output_path: Option<String>,
    pub translating: bool,
    pub error: Option<FormattedError>,
    pub details_open: bool,
    pub copied_path: bool,
    pub copied_detail: bool,
}

impl DocumentsState {
    #[must_use]
    pub fn initial() -> Self {
        Self {
            checking: false,
            status: None,
            status_error: None,
            selection: None,
            output_path: None,
            translating: false,
            error: None,
            details_open: false,
            copied_path: false,
            copied_detail: false,
        }
    }

    #[must_use]
    pub fn supported(&self) -> bool {
        self.status.as_ref().is_some_and(|status| status.supported)
    }

    #[must_use]
    pub fn formats(&self) -> Vec<String> {
        self.status
            .as_ref()
            .map_or_else(Vec::new, |status| status.formats.clone())
    }

    #[must_use]
    pub fn status_message(&self) -> String {
        if self.checking {
            return copy::CAPABILITY_CHECKING.to_owned();
        }
        if let Some(error) = &self.status_error
            && error.category != "unknown"
        {
            return error.short.clone();
        }
        match &self.status {
            Some(status) if !status.message.is_empty() => status.message.clone(),
            Some(status) if status.supported => copy::CAPABILITY_AVAILABLE_FALLBACK.to_owned(),
            Some(_) => copy::CAPABILITY_UNSUPPORTED_FALLBACK.to_owned(),
            None => copy::CAPABILITY_FAILED.to_owned(),
        }
    }

    #[must_use]
    pub fn file_name(&self) -> String {
        self.selection
            .as_ref()
            .map_or_else(String::new, |picked| picked.file_name.clone())
    }

    #[must_use]
    pub fn file_folder(&self) -> String {
        self.selection.as_ref().map_or_else(String::new, |picked| {
            std::path::Path::new(&picked.file_path)
                .parent()
                .map_or_else(String::new, |folder| folder.to_string_lossy().into_owned())
        })
    }

    #[must_use]
    pub fn file_extension(&self) -> String {
        self.selection
            .as_ref()
            .map_or_else(String::new, |picked| picked.extension.clone())
    }

    #[must_use]
    pub fn file_format_supported(&self) -> bool {
        self.formats().contains(&self.file_extension())
    }

    #[must_use]
    pub fn blocked_reason(&self, target_language: Option<&str>) -> Option<String> {
        if !self.supported() {
            return Some(self.status_message());
        }
        if self.selection.is_none() {
            return Some(copy::REASON_NO_FILE.to_owned());
        }
        if !self.file_format_supported() {
            return Some(copy::reason_bad_extension(
                &self.file_extension(),
                &self.formats(),
            ));
        }
        if target_language.is_none() {
            return Some(copy::REASON_NO_TARGET.to_owned());
        }
        None
    }

    #[must_use]
    pub fn can_translate(&self, target_language: Option<&str>) -> bool {
        self.blocked_reason(target_language).is_none() && !self.translating
    }

    pub fn reset_document_state(&mut self) {
        self.selection = None;
        self.output_path = None;
        self.error = None;
    }
}

#[must_use]
pub fn translate_button_label(target_label: Option<&str>) -> String {
    match target_label {
        Some(label) => copy::translate_to(label),
        None => copy::TRANSLATE_LABEL.to_owned(),
    }
}

#[must_use]
pub fn target_label(languages: &[Language], code: Option<&str>) -> Option<String> {
    let code = code?;
    Some(
        languages
            .iter()
            .find(|language| language.code == code)
            .map_or_else(|| code.to_owned(), |language| language.name.clone()),
    )
}

#[must_use]
pub fn document_source_language(source: &SourceLanguageSelection) -> DocumentSourceLanguage {
    match source {
        SourceLanguageSelection::Auto => DocumentSourceLanguage::Auto(DocumentAutoLanguage {}),
        SourceLanguageSelection::Explicit { code } => {
            DocumentSourceLanguage::Explicit(DocumentExplicitLanguage { code: code.clone() })
        }
    }
}

#[must_use]
pub fn translate_request(
    file_path: &str,
    source: &SourceLanguageSelection,
    target_language: &str,
) -> DocumentTranslateRequest {
    DocumentTranslateRequest {
        file_path: file_path.to_owned(),
        source_language: document_source_language(source),
        target_language: target_language.to_owned(),
    }
}

#[must_use]
pub fn selection_error(message: &str) -> FormattedError {
    FormattedError {
        short: message.to_owned(),
        detail: message.to_owned(),
        category: "unsupported_document_type".to_owned(),
    }
}

#[must_use]
pub fn text_error(message: &str) -> FormattedError {
    FormattedError {
        short: message.to_owned(),
        detail: message.to_owned(),
        category: "unknown".to_owned(),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PickFilter {
    pub name: String,
    pub suffixes: Vec<String>,
}

fn format_suffix(format: &str) -> String {
    format.strip_prefix('.').unwrap_or(format).to_owned()
}

#[must_use]
pub fn file_patterns(suffixes: &[String]) -> Vec<String> {
    suffixes
        .iter()
        .flat_map(|suffix| {
            [
                format!("*.{suffix}"),
                format!("*.{}", suffix.to_uppercase()),
            ]
        })
        .collect()
}

#[must_use]
pub fn pick_filters(formats: &[String]) -> Vec<PickFilter> {
    let mut filters = Vec::new();
    if !formats.is_empty() {
        filters.push(PickFilter {
            name: copy::FILTER_SUPPORTED.to_owned(),
            suffixes: formats.iter().map(|format| format_suffix(format)).collect(),
        });
    }
    filters.push(PickFilter {
        name: copy::FILTER_ALL_FILES.to_owned(),
        suffixes: Vec::new(),
    });
    filters
}

#[must_use]
pub fn category_label(category: &str) -> String {
    opentranslate_core::format_error_category(category).to_owned()
}

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;
