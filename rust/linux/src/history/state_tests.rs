use super::{HistoryState, content_snapshot, format_created_at};
use crate::history::state::HistoryContent;
use crate::history::test_support::{entry, entry_with_codes};

#[test]
fn loading_precedes_every_other_state_history_vue_75_114() {
    let mut state = HistoryState::initial();
    state.error = Some("boom".to_owned());
    state.entries = vec![entry("a", "Hello", "Hallo")];
    state.loading = true;
    assert!(matches!(content_snapshot(&state), HistoryContent::Loading));
}

#[test]
fn error_state_replaces_rows_even_when_entries_remain_pn_3() {
    let mut state = HistoryState::initial();
    state.entries = vec![entry("a", "Hello", "Hallo")];
    state.error = Some("boom".to_owned());
    match content_snapshot(&state) {
        HistoryContent::Error(text) => assert_eq!(text, "boom"),
        other => panic!("expected error state, got {other:?}"),
    }
}

#[test]
fn empty_history_shows_the_today_copy_history_vue_100_102() {
    let state = HistoryState::initial();
    assert!(matches!(content_snapshot(&state), HistoryContent::Empty));
}

#[test]
fn no_results_names_the_query_history_vue_97_99() {
    let mut state = HistoryState::initial();
    state.search_query = "zzz".to_owned();
    match content_snapshot(&state) {
        HistoryContent::NoResults(message) => {
            assert_eq!(message, "No results for \"zzz\"");
        }
        other => panic!("expected no-results state, got {other:?}"),
    }
}

#[test]
fn whitespace_query_still_renders_the_no_results_line() {
    let mut state = HistoryState::initial();
    state.search_query = " ".to_owned();
    assert!(!state.search_active());
    assert!(matches!(
        content_snapshot(&state),
        HistoryContent::NoResults(_)
    ));
}

#[test]
fn list_state_snapshots_the_rows_in_order() {
    let mut state = HistoryState::initial();
    state.entries = vec![entry("a", "Hello", "Hallo"), entry("b", "Hi", "Hallo")];
    match content_snapshot(&state) {
        HistoryContent::List(rows) => {
            assert_eq!(rows.len(), 2);
            assert_eq!(rows[0].source, "Hello");
            assert_eq!(rows[1].translated, "Hallo");
        }
        other => panic!("expected list state, got {other:?}"),
    }
}

#[test]
fn meta_line_keeps_the_arrow_and_dot_separators_history_entry_vue_26_28() {
    let row = super::entry_row_snapshot(&entry("a", "Hello", "Hallo"));
    assert!(row.meta.contains('→'));
    assert!(row.meta.contains('·'));
    assert!(row.meta.starts_with("en → de · libretranslate · "));
}

#[test]
fn entry_row_texts_and_codes_pass_through_verbatim() {
    let row = super::entry_row_snapshot(&entry_with_codes("es", "pt_BR"));
    assert_eq!(row.source, "Hello");
    assert_eq!(row.translated, "Hallo");
    assert!(row.meta.starts_with("es → pt_BR · libretranslate · "));
}

#[test]
fn created_at_falls_back_to_the_raw_stamp_when_unparsable() {
    assert_eq!(format_created_at("not-a-date"), "not-a-date");
}

#[test]
fn created_at_renders_a_localized_shape_in_any_zone() {
    let raw = "2023-11-14T22:13:20.000Z";
    let formatted = format_created_at(raw);
    assert_ne!(formatted, raw);
    assert!(!formatted.contains('T'));
    assert!(
        formatted
            .chars()
            .any(|character| character.is_ascii_digit())
    );
    assert!(formatted.contains(':'));
}
