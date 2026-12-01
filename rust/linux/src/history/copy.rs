pub const HISTORY_TITLE: &str = "History";
pub const CLEAR_ALL_LABEL: &str = "Clear All";
pub const CLEAR_ALL_ACCESSIBLE: &str = "Clear all history";
pub const SEARCH_PLACEHOLDER: &str = "Search history...";
pub const SEARCH_ACCESSIBLE: &str = "Search history";
pub const EMPTY_TITLE: &str = "No translation history yet";
pub const OPEN_LABEL: &str = "Open";
pub const OPEN_ACCESSIBLE: &str = "Reopen in editor";
pub const DELETE_LABEL: &str = "Delete";
pub const DELETE_ACCESSIBLE: &str = "Delete entry";

#[must_use]
pub fn no_results_for(query: &str) -> String {
    format!("No results for \"{query}\"")
}

#[must_use]
pub fn meta_line(source: &str, target: &str, provider: &str, created: &str) -> String {
    format!("{source} → {target} · {provider} · {created}")
}
