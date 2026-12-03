use opentranslate_core::types::history::{
    HistoryAddRequest, HistoryDeleteRequest, HistoryEntry, HistoryListRequest,
    HistorySearchRequest, HistoryToggleRequest,
};

use crate::records::{
    FfiHistoryAddRequest, FfiHistoryDeleteRequest, FfiHistoryEntry, FfiHistoryListRequest,
    FfiHistorySearchRequest, FfiHistoryToggleRequest,
};

impl From<HistoryEntry> for FfiHistoryEntry {
    fn from(entry: HistoryEntry) -> Self {
        Self {
            id: entry.id,
            source_text: entry.source_text,
            translated_text: entry.translated_text,
            source_language_code: entry.source_language_code,
            target_language_code: entry.target_language_code,
            provider: entry.provider,
            created_at: entry.created_at,
        }
    }
}

impl From<FfiHistoryAddRequest> for HistoryAddRequest {
    fn from(request: FfiHistoryAddRequest) -> Self {
        Self {
            source_text: request.source_text,
            translated_text: request.translated_text,
            source_language_code: request.source_language_code,
            target_language_code: request.target_language_code,
            provider: request.provider,
        }
    }
}

impl From<FfiHistoryListRequest> for HistoryListRequest {
    fn from(request: FfiHistoryListRequest) -> Self {
        Self {
            limit: request.limit,
            offset: request.offset,
        }
    }
}

impl From<FfiHistorySearchRequest> for HistorySearchRequest {
    fn from(request: FfiHistorySearchRequest) -> Self {
        Self {
            query: request.query,
            limit: request.limit,
        }
    }
}

impl From<FfiHistoryDeleteRequest> for HistoryDeleteRequest {
    fn from(request: FfiHistoryDeleteRequest) -> Self {
        Self { id: request.id }
    }
}

impl From<FfiHistoryToggleRequest> for HistoryToggleRequest {
    fn from(request: FfiHistoryToggleRequest) -> Self {
        Self {
            enabled: request.enabled,
        }
    }
}
