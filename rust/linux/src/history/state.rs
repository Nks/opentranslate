use std::rc::Rc;

use glib::DateTime;
use opentranslate_core::types::history::HistoryEntry;
use opentranslate_core::types::js_template_string;

use super::copy;

pub type ReopenHandler = Rc<dyn Fn(HistoryEntry)>;

#[derive(Clone, Debug)]
pub struct HistoryState {
    pub entries: Vec<HistoryEntry>,
    pub loading: bool,
    pub error: Option<String>,
    pub search_query: String,
}

impl HistoryState {
    #[must_use]
    pub fn initial() -> Self {
        Self {
            entries: Vec::new(),
            loading: false,
            error: None,
            search_query: String::new(),
        }
    }

    #[must_use]
    pub fn has_entries(&self) -> bool {
        !self.entries.is_empty()
    }

    #[must_use]
    pub fn search_active(&self) -> bool {
        !self.search_query.trim().is_empty()
    }

    #[must_use]
    pub fn query_present(&self) -> bool {
        !self.search_query.is_empty()
    }
}

#[derive(Clone, Debug)]
pub struct EntryRowSnapshot {
    pub entry: HistoryEntry,
    pub meta: String,
    pub source: String,
    pub translated: String,
}

#[derive(Clone, Debug)]
pub enum HistoryContent {
    Loading,
    Error(String),
    NoResults(String),
    Empty,
    List(Vec<EntryRowSnapshot>),
}

#[must_use]
pub fn content_snapshot(state: &HistoryState) -> HistoryContent {
    if state.loading {
        return HistoryContent::Loading;
    }
    if let Some(error) = &state.error {
        return HistoryContent::Error(error.clone());
    }
    if state.has_entries() {
        return HistoryContent::List(state.entries.iter().map(entry_row_snapshot).collect());
    }
    if state.query_present() {
        return HistoryContent::NoResults(copy::no_results_for(&state.search_query));
    }
    HistoryContent::Empty
}

#[must_use]
pub fn entry_row_snapshot(entry: &HistoryEntry) -> EntryRowSnapshot {
    EntryRowSnapshot {
        entry: entry.clone(),
        meta: copy::meta_line(
            &js_template_string(Some(&entry.source_language_code)),
            &js_template_string(Some(&entry.target_language_code)),
            &js_template_string(Some(&entry.provider)),
            &format_created_at(&entry.created_at),
        ),
        source: js_template_string(Some(&entry.source_text)),
        translated: js_template_string(Some(&entry.translated_text)),
    }
}

#[must_use]
pub fn format_created_at(iso: &str) -> String {
    DateTime::from_iso8601(iso, None)
        .ok()
        .and_then(|moment| moment.to_local().ok())
        .and_then(|local| local.format("%x %X").ok())
        .map_or_else(|| iso.to_owned(), |text| text.to_string())
}

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;
