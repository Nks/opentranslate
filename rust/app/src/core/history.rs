use crate::core::Core;
use crate::error::CoreError;
use crate::types::history::{
    HistoryAddRequest, HistoryDeleteRequest, HistoryEntry, HistoryListRequest,
    HistorySearchRequest, HistoryToggleRequest,
};

impl Core {
    /// `history:add`: echoes the stored entry, or `None` while history is
    /// disabled in the core's own settings store.
    ///
    /// # Errors
    /// The history service's store-init, binding, constraint, and settings
    /// errors, unchanged.
    pub fn history_add(
        &self,
        input: &HistoryAddRequest,
    ) -> Result<Option<HistoryEntry>, CoreError> {
        self.history.history_add(input)
    }

    /// `history:list`: newest first, `limit` defaulting to 50 and `offset`
    /// to 0.
    ///
    /// # Errors
    /// The history service's store-init and SQLite errors, unchanged.
    pub fn history_list(&self, input: &HistoryListRequest) -> Result<Vec<HistoryEntry>, CoreError> {
        self.history.history_list(input)
    }

    /// `history:search`: raw `LIKE '%<query>%'` with the query coerced to
    /// text.
    ///
    /// # Errors
    /// The history service's store-init and SQLite errors, unchanged.
    pub fn history_search(
        &self,
        input: &HistorySearchRequest,
    ) -> Result<Vec<HistoryEntry>, CoreError> {
        self.history.history_search(input)
    }

    /// `history:delete`: removes the row; an unknown or explicitly-null id
    /// is a silent no-op.
    ///
    /// # Errors
    /// The history service's store-init and SQLite errors, unchanged.
    pub fn history_delete(&self, input: &HistoryDeleteRequest) -> Result<(), CoreError> {
        self.history.history_delete(input)
    }

    /// `history:clear`: deletes every row, leaving settings untouched.
    ///
    /// # Errors
    /// The history service's store-init and SQLite errors, unchanged.
    pub fn history_clear(&self) -> Result<(), CoreError> {
        self.history.history_clear()
    }

    /// `history:toggle`: writes `historyEnabled` through the core's settings
    /// store; the CONTRACT section 3 note 1 re-apply belongs to
    /// `settings:update`/`settings:reset` only, so no event fires here.
    ///
    /// # Errors
    /// The store-init failure and whatever the settings save reports for
    /// non-boolean input, unchanged.
    pub fn history_toggle(&self, input: &HistoryToggleRequest) -> Result<(), CoreError> {
        self.history.history_toggle(input)
    }
}
