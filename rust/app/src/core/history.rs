use crate::core::Core;
use crate::error::CoreError;
use crate::types::history::{
    HistoryAddRequest, HistoryDeleteRequest, HistoryEntry, HistoryListRequest,
    HistorySearchRequest, HistoryToggleRequest,
};

impl Core {
    pub fn history_add(
        &self,
        input: &HistoryAddRequest,
    ) -> Result<Option<HistoryEntry>, CoreError> {
        self.history.history_add(input)
    }

    pub fn history_list(&self, input: &HistoryListRequest) -> Result<Vec<HistoryEntry>, CoreError> {
        self.history.history_list(input)
    }

    pub fn history_search(
        &self,
        input: &HistorySearchRequest,
    ) -> Result<Vec<HistoryEntry>, CoreError> {
        self.history.history_search(input)
    }

    pub fn history_delete(&self, input: &HistoryDeleteRequest) -> Result<(), CoreError> {
        self.history.history_delete(input)
    }

    pub fn history_clear(&self) -> Result<(), CoreError> {
        self.history.history_clear()
    }

    pub fn history_toggle(&self, input: &HistoryToggleRequest) -> Result<(), CoreError> {
        self.history.history_toggle(input)
    }
}
