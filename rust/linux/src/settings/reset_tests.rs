use super::{ResetEffect, ResetFlow};

fn opened_flow() -> ResetFlow {
    let mut flow = ResetFlow::default();
    assert!(flow.open_dialog());
    flow
}

fn resetting_flow() -> ResetFlow {
    let mut flow = opened_flow();
    assert_eq!(flow.on_response(true), ResetEffect::BeginReset);
    flow
}

#[test]
fn a_close_request_during_a_reset_keeps_the_dialog() {
    let mut flow = resetting_flow();
    assert_eq!(flow.on_close_request(), ResetEffect::KeepOpen);
    assert!(flow.is_open());
    assert_eq!(flow.on_response(true), ResetEffect::KeepOpen);
    assert_eq!(flow.on_response(false), ResetEffect::KeepOpen);
}

#[test]
fn a_failed_reset_leaves_the_dialog_open_and_reset_works_again() {
    let mut flow = resetting_flow();
    assert_eq!(flow.on_completed(false), ResetEffect::ReenableCancel);
    assert!(flow.is_open());
    assert_eq!(flow.on_close_request(), ResetEffect::CloseDialog);
    assert!(!flow.is_open());
    assert!(flow.open_dialog());
}

#[test]
fn a_successful_reset_closes_the_dialog_and_reset_works_again() {
    let mut flow = resetting_flow();
    assert_eq!(flow.on_completed(true), ResetEffect::CloseDialog);
    assert!(!flow.is_open());
    assert!(flow.open_dialog());
}

#[test]
fn only_one_dialog_is_open_at_a_time() {
    let mut flow = opened_flow();
    assert!(!flow.open_dialog());
    assert!(flow.is_open());
}

#[test]
fn cancelling_and_escape_close_the_dialog_and_reopen_is_allowed() {
    let mut flow = opened_flow();
    assert_eq!(flow.on_response(false), ResetEffect::CloseDialog);
    assert!(!flow.is_open());
    assert!(flow.open_dialog());
    assert_eq!(flow.on_close_request(), ResetEffect::CloseDialog);
    assert!(!flow.is_open());
    assert!(flow.open_dialog());
}

#[test]
fn completing_again_after_a_failure_starts_a_clean_reset() {
    let mut flow = resetting_flow();
    assert_eq!(flow.on_completed(false), ResetEffect::ReenableCancel);
    assert_eq!(flow.on_response(true), ResetEffect::BeginReset);
    assert_eq!(flow.on_close_request(), ResetEffect::KeepOpen);
    assert_eq!(flow.on_completed(true), ResetEffect::CloseDialog);
}
