use opentranslate_core::error::{CoreError, ErrorParts};
use opentranslate_core::types::history::{
    HistoryAddRequest, HistoryDeleteRequest, HistoryEntry, HistoryListRequest,
    HistorySearchRequest, HistoryToggleRequest,
};

use crate::records::{
    FfiHistoryAddRequest, FfiHistoryDeleteRequest, FfiHistoryEntry, FfiHistoryListRequest,
    FfiHistorySearchRequest, FfiHistoryToggleRequest,
};

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn whole_u32(field: &str, value: Option<f64>) -> Result<Option<u32>, CoreError> {
    let Some(number) = value else {
        return Ok(None);
    };
    if number.fract() != 0.0 || number < 0.0 || number > f64::from(u32::MAX) {
        let app_text = format!(
            "Invalid history request: {field} must be a whole number from 0 to {}: ",
            u32::MAX
        );
        let detail = number.to_string();
        let message = format!("{app_text}{detail}");
        return Err(CoreError::Unknown(ErrorParts::with_detail(
            "Error", &message, &app_text, &detail,
        )));
    }
    Ok(Some(number as u32))
}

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

impl FfiHistoryListRequest {
    pub(crate) fn into_core_request(self) -> Result<HistoryListRequest, CoreError> {
        Ok(HistoryListRequest {
            limit: whole_u32("limit", self.limit)?,
            offset: whole_u32("offset", self.offset)?,
        })
    }
}

impl FfiHistorySearchRequest {
    pub(crate) fn into_core_request(self) -> Result<HistorySearchRequest, CoreError> {
        Ok(HistorySearchRequest {
            query: self.query,
            limit: whole_u32("limit", self.limit)?,
        })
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
