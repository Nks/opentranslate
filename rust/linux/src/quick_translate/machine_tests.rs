use super::{Action, ChordController, DialogKind};
use crate::copy;

pub(super) const GOOD: &str = "CommandOrControl+C+C";
pub(super) const ALT_PRIMARY: &str = "Alt+Shift+C+C";
pub(super) const OTHER_GOOD: &str = "CommandOrControl+T+T";
pub(super) const PARSE_FAIL: &str = "definitely-not-a-shortcut";

pub(super) fn rejection(accelerator: &str) -> String {
    format!(
        "Primary modifier \"alt\" is not supported for the global quick-translate shortcut; {accelerator}"
    )
}

#[derive(Debug)]
pub(super) struct Expectation {
    kind: DialogKind,
    title: &'static str,
    message: &'static str,
    detail: String,
}

pub(super) fn unavailable(reason: &str) -> Expectation {
    Expectation {
        kind: DialogKind::Unavailable,
        title: copy::QT_UNAVAILABLE_TITLE,
        message: copy::QT_UNAVAILABLE_MESSAGE,
        detail: format!("{}\n\nDetails: {reason}", copy::QT_UNAVAILABLE_DETAIL),
    }
}

pub(super) fn not_applied(previous: &str, reason: &str) -> Expectation {
    Expectation {
        kind: DialogKind::NotApplied,
        title: copy::QT_NOT_APPLIED_TITLE,
        message: copy::QT_NOT_APPLIED_MESSAGE,
        detail: copy::qt_not_applied_detail(previous, reason),
    }
}

pub(super) type Check = (
    &'static str,
    bool,
    Result<(), String>,
    Option<Action>,
    Option<Expectation>,
);

pub(super) struct Row {
    pub(super) label: &'static str,
    pub(super) checks: Vec<Check>,
}

pub(super) fn run(row: &Row) {
    let mut controller = ChordController::new();
    for (accelerator, enabled, outcome, expected_action, expected_notice) in &row.checks {
        let action = controller.decide(accelerator, *enabled);
        assert_eq!(
            Some(action),
            *expected_action,
            "{}: decide({accelerator}, {enabled}) unexpected action",
            row.label
        );
        if matches!(action, Action::Ignore) {
            assert!(
                expected_notice.is_none(),
                "{}: ignore never notifies",
                row.label
            );
        }
        let notice = controller.resolve(action, accelerator, outcome);
        let rendered = notice.map(|value| (value.kind, value.title, value.message, value.detail));
        let expected = expected_notice
            .as_ref()
            .map(|value| (value.kind, value.title, value.message, value.detail.clone()));
        assert_eq!(rendered, expected, "{}: notice mismatch", row.label);
    }
}

#[test]
fn start_registers_and_remembers_the_valid_chord() {
    run(&Row {
        label: "start: registerObserver success sets lastApplied (quick-translate-controller.ts:142-144)",
        checks: vec![(GOOD, true, Ok(()), Some(Action::FirstRegister), None)],
    });
}

#[test]
fn ignored_when_neither_accelerator_nor_enabled_changed() {
    run(&Row {
        label: "applyFromSettings: early return when accelerator===lastApplied && enabled===lastEnabled (quick-translate-controller.ts:148-150)",
        checks: vec![
            (GOOD, true, Ok(()), Some(Action::FirstRegister), None),
            (GOOD, true, Ok(()), Some(Action::Ignore), None),
        ],
    });
}

#[test]
fn going_back_to_the_applied_chord_rearms_a_shown_failure() {
    run(&Row {
        label: "Ignore happens only when the settings return to the applied chord (:148-150); a later retry of the failing chord is a new failure with nothing registered, so Electron warns again (:117-125,169-176)",
        checks: vec![
            (GOOD, true, Ok(()), Some(Action::FirstRegister), None),
            (
                ALT_PRIMARY,
                true,
                Err(rejection(ALT_PRIMARY)),
                Some(Action::ReRegister),
                Some(not_applied("Ctrl+C+C", &rejection(ALT_PRIMARY))),
            ),
            (GOOD, true, Ok(()), Some(Action::Ignore), None),
            (
                ALT_PRIMARY,
                true,
                Err(rejection(ALT_PRIMARY)),
                Some(Action::ReRegister),
                Some(not_applied("Ctrl+C+C", &rejection(ALT_PRIMARY))),
            ),
        ],
    });
}

#[test]
fn start_with_rejected_chord_warns_unavailable_not_not_applied() {
    run(&Row {
        label: "start: lastEnabled set before registering (:134), failing registerObserver shows the unavailable copy (:117-125, quick-translate-messages.ts:22-31)",
        checks: vec![(
            ALT_PRIMARY,
            true,
            Err(rejection(ALT_PRIMARY)),
            Some(Action::FirstRegister),
            Some(unavailable(&rejection(ALT_PRIMARY))),
        )],
    });
}

#[test]
fn start_disabled_records_last_applied_without_registering() {
    run(&Row {
        label: "start: !enabled sets lastApplied and returns (:136-139)",
        checks: vec![
            (ALT_PRIMARY, false, Ok(()), Some(Action::Disable), None),
            (ALT_PRIMARY, false, Ok(()), Some(Action::Ignore), None),
        ],
    });
}

#[test]
fn enable_after_disabled_warns_unavailable_not_not_applied() {
    run(&Row {
        label: "applyFromSettings: !registrar || !lastEnabled takes the registerObserver branch (:160-166), failure shows the unavailable copy (:117-125)",
        checks: vec![
            (GOOD, true, Ok(()), Some(Action::FirstRegister), None),
            (GOOD, false, Ok(()), Some(Action::Disable), None),
            (
                ALT_PRIMARY,
                true,
                Err(rejection(ALT_PRIMARY)),
                Some(Action::FirstRegister),
                Some(unavailable(&rejection(ALT_PRIMARY))),
            ),
        ],
    });
}

#[test]
fn change_while_enabled_warns_not_applied_with_the_previous_chord() {
    run(&Row {
        label: "applyFromSettings: registrar exists and lastEnabled true re-registers (:169-176), detail names the previous shortcut formatted (formatPrevious :96-105)",
        checks: vec![
            (GOOD, true, Ok(()), Some(Action::FirstRegister), None),
            (
                ALT_PRIMARY,
                true,
                Err(rejection(ALT_PRIMARY)),
                Some(Action::ReRegister),
                Some(not_applied("Ctrl+C+C", &rejection(ALT_PRIMARY))),
            ),
        ],
    });
}

#[test]
fn not_applied_shows_none_when_start_never_succeeded() {
    run(&Row {
        label: "formatPrevious returns \"(none)\" while lastApplied is null (:97-98), reached because start set lastEnabled before failing (:134,142)",
        checks: vec![
            (
                ALT_PRIMARY,
                true,
                Err(rejection(ALT_PRIMARY)),
                Some(Action::FirstRegister),
                Some(unavailable(&rejection(ALT_PRIMARY))),
            ),
            (
                PARSE_FAIL,
                true,
                Err("Shortcut must include at least one modifier and one key".to_owned()),
                Some(Action::ReRegister),
                Some(not_applied(
                    "(none)",
                    "Shortcut must include at least one modifier and one key",
                )),
            ),
        ],
    });
}
