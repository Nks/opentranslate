use opentranslate_core::types::documents::{
    DocumentAutoLanguage, DocumentExplicitLanguage, DocumentSourceLanguage,
    DocumentTranslateRequest,
};

use crate::records::{FfiDocumentSourceLanguage, FfiDocumentTranslateRequest};

impl From<FfiDocumentSourceLanguage> for DocumentSourceLanguage {
    fn from(source: FfiDocumentSourceLanguage) -> Self {
        match source {
            FfiDocumentSourceLanguage::Auto => Self::Auto(DocumentAutoLanguage {}),
            FfiDocumentSourceLanguage::Explicit { code } => {
                Self::Explicit(DocumentExplicitLanguage { code })
            }
        }
    }
}

impl From<DocumentSourceLanguage> for FfiDocumentSourceLanguage {
    fn from(source: DocumentSourceLanguage) -> Self {
        match source {
            DocumentSourceLanguage::Auto(_) => Self::Auto,
            DocumentSourceLanguage::Explicit(explicit) => Self::Explicit {
                code: explicit.code,
            },
        }
    }
}

impl From<FfiDocumentTranslateRequest> for DocumentTranslateRequest {
    fn from(request: FfiDocumentTranslateRequest) -> Self {
        Self {
            file_path: request.file_path,
            source_language: request.source_language.into(),
            target_language: request.target_language,
        }
    }
}

impl From<DocumentTranslateRequest> for FfiDocumentTranslateRequest {
    fn from(request: DocumentTranslateRequest) -> Self {
        Self {
            file_path: request.file_path,
            source_language: request.source_language.into(),
            target_language: request.target_language,
        }
    }
}
