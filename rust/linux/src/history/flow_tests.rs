use std::time::{Duration, Instant};

use crate::history::state::HistoryState;
use crate::history::test_support::{
    FakeHistoryPort, app_error, debounce_harness, entry, harness, harness_with,
};
use serde_json::json;

fn context_iterated_until(deadline_window: Duration, done: impl Fn() -> bool) {
    let context = glib::MainContext::default();
    let deadline = Instant::now() + deadline_window;
    while !done() && Instant::now() < deadline {
        context.iteration(true);
    }
}

#[test]
fn blank_query_loads_the_list_with_core_defaults() {
    let h = harness(FakeHistoryPort::default());
    h.session.load_now();
    assert_eq!(h.port.list_calls.get(), 1);
    assert_eq!(h.port.searches.borrow().len(), 0);
    assert!(!h.state.borrow().loading);
}

#[test]
fn typed_query_loads_through_search_with_the_raw_text_use_history_22_26() {
    let port = FakeHistoryPort::default();
    port.search_outcomes
        .borrow_mut()
        .push(Ok(vec![entry("a", "Hello", "Hallo")]));
    let h = harness(port);
    h.session.on_query("cat".to_owned());
    h.session.cancel_timer();
    h.session.load_now();
    assert_eq!(*h.port.searches.borrow(), vec!["cat".to_owned()]);
    assert_eq!(h.state.borrow().entries.len(), 1);
}

#[test]
fn whitespace_query_reloads_the_full_list_use_history_22_pn_2() {
    let h = harness(FakeHistoryPort::default());
    h.session.on_query("   ".to_owned());
    h.session.cancel_timer();
    h.session.load_now();
    assert_eq!(h.port.list_calls.get(), 1);
    assert_eq!(h.port.searches.borrow().len(), 0);
}

#[test]
fn failed_load_shows_the_core_detail_use_history_27_28() {
    let port = FakeHistoryPort::default();
    port.list_outcomes
        .borrow_mut()
        .push(Err(app_error("History store is unavailable.")));
    let h = harness(port);
    h.session.load_now();
    let state = h.state.borrow();
    assert_eq!(
        state.error.as_deref(),
        Some("[internal_app_error] AppError: History store is unavailable.")
    );
    assert!(!state.loading);
}

#[test]
fn delete_success_filters_the_row_without_a_confirmation_use_history_36_43() {
    let mut state = HistoryState::initial();
    state.entries = vec![entry("a", "Hello", "Hallo"), entry("b", "Hi", "Halo")];
    let h = harness_with(FakeHistoryPort::default(), state);
    h.session.delete_entry("a".to_owned());
    let state = h.state.borrow();
    assert_eq!(state.entries.len(), 1);
    assert_eq!(state.entries[0].id, "b");
    assert!(state.error.is_none());
}

#[test]
fn delete_failure_sets_the_error_state_pn_3() {
    let port = FakeHistoryPort::default();
    port.delete_outcomes
        .borrow_mut()
        .push(Err(app_error("nope")));
    let mut state = HistoryState::initial();
    state.entries = vec![entry("a", "Hello", "Hallo")];
    let h = harness_with(port, state);
    h.session.delete_entry("a".to_owned());
    let state = h.state.borrow();
    assert_eq!(state.entries.len(), 1);
    assert!(state.error.is_some());
}

#[test]
fn clear_empties_the_local_list_use_history_45_52() {
    let mut state = HistoryState::initial();
    state.entries = vec![entry("a", "Hello", "Hallo")];
    let h = harness_with(FakeHistoryPort::default(), state);
    h.session.clear_all();
    assert_eq!(h.port.clear_calls.get(), 1);
    assert!(h.state.borrow().entries.is_empty());
}

#[test]
fn reopen_hands_the_full_entry_to_the_editor_handler() {
    let h = harness(FakeHistoryPort::default());
    h.session.reopen_entry(entry("a", "Hello", "Hallo"));
    let reopens = h.reopens.borrow();
    assert_eq!(reopens.len(), 1);
    assert_eq!(reopens[0].source_text, json!("Hello"));
}

#[test]
fn renders_landed_on_every_load_transition() {
    let h = harness(FakeHistoryPort::default());
    h.session.load_now();
    assert!(h.host.render_count() >= 2);
}

#[test]
fn a_fired_search_timer_leaves_no_id_for_the_next_query() {
    let port = FakeHistoryPort::default();
    port.search_outcomes
        .borrow_mut()
        .push(Ok(vec![entry("a", "Hello", "Hallo")]));
    let h = debounce_harness(port);
    h.session.on_query("cat".to_owned());
    context_iterated_until(Duration::from_secs(5), || {
        !h.port.searches.borrow().is_empty()
    });
    assert_eq!(*h.port.searches.borrow(), vec!["cat".to_owned()]);
    assert!(!h.state.borrow().loading);
    assert_eq!(h.host.cancelled.get(), 0);
    h.session.on_query("cats".to_owned());
    assert_eq!(h.host.scheduled.get(), 2);
    assert_eq!(h.host.cancelled.get(), 0);
    h.session.cancel_timer();
    assert_eq!(h.host.cancelled.get(), 1);
}

#[test]
fn typing_schedules_one_debounce_per_keystroke_use_history_33_54() {
    let h = harness(FakeHistoryPort::default());
    h.session.on_query("cat".to_owned());
    h.session.on_query("cats".to_owned());
    assert_eq!(h.host.scheduled.get(), 2);
    assert_eq!(h.state.borrow().search_query, "cats");
    assert!(h.port.searches.borrow().is_empty());
}
