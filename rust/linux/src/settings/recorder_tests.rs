use super::{RecorderKeyInput, RecorderModel, RecorderOutcome};
use crate::settings::copy;

fn key(name: &str) -> RecorderKeyInput {
    RecorderKeyInput {
        name: name.to_owned(),
        unicode: name.chars().next().filter(|_| name.chars().count() == 1),
        meta: false,
        ctrl: false,
        alt: false,
        shift: false,
    }
}

fn chord(name: &str, unicode: Option<char>) -> RecorderKeyInput {
    let mut input = key(name);
    input.unicode = unicode;
    input.ctrl = true;
    input
}

fn recording_model() -> RecorderModel {
    let mut model = RecorderModel::new(copy::PLATFORM_LINUX, "CommandOrControl+C+C");
    model.toggle();
    assert!(model.is_recording());
    model
}

#[test]
fn toggle_moves_between_the_combo_and_the_recording_prompt() {
    let mut model = RecorderModel::new(copy::PLATFORM_LINUX, "CommandOrControl+C+C");
    assert_eq!(model.button_text(), "Ctrl+C+C");
    model.toggle();
    assert_eq!(model.button_text(), copy::RECORDER_RECORDING);
    model.toggle();
    assert_eq!(model.button_text(), "Ctrl+C+C");
}

#[test]
fn escape_cancels_recording_and_keeps_the_value() {
    let mut model = recording_model();
    assert_eq!(model.handle_key(&key("Escape")), RecorderOutcome::Cancelled);
    assert!(!model.is_recording());
    assert_eq!(model.display_value(), "Ctrl+C+C");
}

#[test]
fn tab_shift_tab_and_return_are_consumed_but_never_accepted() {
    let mut model = recording_model();
    for name in ["Tab", "ISO_Left_Tab", "Return"] {
        assert_eq!(model.handle_key(&key(name)), RecorderOutcome::Ignored);
        assert!(model.is_recording());
    }
}

#[test]
fn a_letter_without_modifiers_reports_the_modifier_message_and_keeps_recording() {
    let mut model = recording_model();
    let outcome = model.handle_key(&key("k"));
    assert_eq!(
        outcome,
        RecorderOutcome::Error(copy::RECORDER_MISSING_MODIFIER.to_owned())
    );
    assert!(model.is_recording());
}

#[test]
fn ctrl_letter_commits_the_repeated_chord_and_stops_recording() {
    let mut model = recording_model();
    let outcome = model.handle_key(&chord("k", Some('k')));
    assert_eq!(outcome, RecorderOutcome::Committed("Ctrl+K+K".to_owned()));
    assert!(!model.is_recording());
}

#[test]
fn modifiers_follow_the_fixed_order_meta_ctrl_alt_shift() {
    let mut model = recording_model();
    let mut input = key("3");
    input.unicode = Some('3');
    input.shift = true;
    input.alt = true;
    input.meta = true;
    input.ctrl = true;
    assert_eq!(
        model.handle_key(&input),
        RecorderOutcome::Committed("Meta+Ctrl+Alt+Shift+3+3".to_owned())
    );
}

#[test]
fn function_keys_commit_and_shifted_letters_uppercase() {
    let mut model = recording_model();
    assert_eq!(
        model.handle_key(&chord("F12", None)),
        RecorderOutcome::Committed("Ctrl+F12+F12".to_owned())
    );
    model.toggle();
    assert_eq!(
        model.handle_key(&chord("A", Some('A'))),
        RecorderOutcome::Committed("Ctrl+A+A".to_owned())
    );
}

#[test]
fn other_keys_are_ignored_while_recording_continues() {
    let mut model = recording_model();
    for input in [
        key("space"),
        key("F25"),
        key("F0"),
        key("Delete"),
        RecorderKeyInput {
            name: "period".to_owned(),
            unicode: Some('.'),
            meta: false,
            ctrl: false,
            alt: false,
            shift: false,
        },
    ] {
        assert_eq!(model.handle_key(&input), RecorderOutcome::Ignored);
        assert!(model.is_recording());
    }
}

#[test]
fn handled_keys_do_nothing_before_recording_starts() {
    let model_platform = copy::PLATFORM_LINUX;
    let mut model = RecorderModel::new(model_platform, "");
    assert_eq!(
        model.handle_key(&chord("k", Some('k'))),
        RecorderOutcome::Ignored
    );
    assert_eq!(model.button_text(), copy::RECORDER_UNSET);
    assert!(!model.shows_clear());
}

#[test]
fn a_new_accelerator_value_drops_recording_like_the_vue_watch() {
    let mut model = recording_model();
    model.set_accelerator("Ctrl+K+K");
    assert!(!model.is_recording());
    assert_eq!(model.display_value(), "Ctrl+K+K");
    model.set_accelerator("Ctrl+K+K");
    assert_eq!(model.button_text(), "Ctrl+K+K");
}

#[test]
fn an_unparseable_stored_value_shows_raw_text_and_cancel_keeps_it() {
    let mut model = RecorderModel::new(copy::PLATFORM_LINUX, "mystery combo");
    assert_eq!(model.button_text(), "mystery combo");
    assert!(model.shows_clear());
    model.toggle();
    assert_eq!(model.handle_key(&key("Escape")), RecorderOutcome::Cancelled);
    assert_eq!(model.button_text(), "mystery combo");
}
