use super::Action;
use super::tests::{ALT_PRIMARY, GOOD, OTHER_GOOD, Row, not_applied, run, unavailable};

#[test]
fn observer_start_failure_is_a_registration_failure() {
    run(&Row {
        label: "registrar applyInternal: nextObserver.start() catch returns {ok:false, reason: err.message} (quick-translate-registrar.ts:102-110); the start branch renders it as the unavailable copy (:117-125)",
        checks: vec![(
            GOOD,
            true,
            Err("cannot open the X RECORD connection".to_owned()),
            Some(Action::FirstRegister),
            Some(unavailable("cannot open the X RECORD connection")),
        )],
    });
}

#[test]
fn observer_start_failure_while_enabled_is_a_re_registration_failure() {
    run(&Row {
        label: "re-registration failing keeps the previous chord and names it (:169-176)",
        checks: vec![
            (GOOD, true, Ok(()), Some(Action::FirstRegister), None),
            (
                OTHER_GOOD,
                true,
                Err("cannot open the X RECORD connection".to_owned()),
                Some(Action::ReRegister),
                Some(not_applied(
                    "Ctrl+C+C",
                    "cannot open the X RECORD connection",
                )),
            ),
        ],
    });
}

#[test]
fn success_after_failure_returns_the_chord_to_service() {
    run(&Row {
        label: "re-registration success sets lastApplied and lastEnabled (:182-183)",
        checks: vec![
            (
                ALT_PRIMARY,
                true,
                Err("boom".to_owned()),
                Some(Action::FirstRegister),
                Some(unavailable("boom")),
            ),
            (ALT_PRIMARY, true, Ok(()), Some(Action::ReRegister), None),
            (ALT_PRIMARY, true, Ok(()), Some(Action::Ignore), None),
        ],
    });
}

#[test]
fn same_failure_shows_once_then_a_success_rearms_it() {
    run(&Row {
        label: "deliberate difference: the same failure is not shown twice in a row for the same accelerator; applyFromSettings success in between re-arms (:169-183)",
        checks: vec![
            (GOOD, true, Ok(()), Some(Action::FirstRegister), None),
            (
                ALT_PRIMARY,
                true,
                Err("boom".to_owned()),
                Some(Action::ReRegister),
                Some(not_applied("Ctrl+C+C", "boom")),
            ),
            (
                ALT_PRIMARY,
                true,
                Err("boom".to_owned()),
                Some(Action::ReRegister),
                None,
            ),
            (OTHER_GOOD, true, Ok(()), Some(Action::ReRegister), None),
            (
                ALT_PRIMARY,
                true,
                Err("boom".to_owned()),
                Some(Action::ReRegister),
                Some(not_applied("Ctrl+T+T", "boom")),
            ),
        ],
    });
}

#[test]
fn different_failing_chords_warn_separately() {
    run(&Row {
        label: "deliberate difference dedupes per accelerator, not per reason (:169-176)",
        checks: vec![
            (GOOD, true, Ok(()), Some(Action::FirstRegister), None),
            (
                ALT_PRIMARY,
                true,
                Err("boom".to_owned()),
                Some(Action::ReRegister),
                Some(not_applied("Ctrl+C+C", "boom")),
            ),
            (
                "Alt+Shift+T+T",
                true,
                Err("boom".to_owned()),
                Some(Action::ReRegister),
                Some(not_applied("Ctrl+C+C", "boom")),
            ),
        ],
    });
}

#[test]
fn disable_then_the_same_failure_warns_again() {
    run(&Row {
        label: "deliberate difference: disabling (:152-157) ends the row of failures; re-enabling the same bad chord warns again (:160-166)",
        checks: vec![
            (GOOD, true, Ok(()), Some(Action::FirstRegister), None),
            (
                ALT_PRIMARY,
                true,
                Err("boom".to_owned()),
                Some(Action::ReRegister),
                Some(not_applied("Ctrl+C+C", "boom")),
            ),
            (GOOD, false, Ok(()), Some(Action::Disable), None),
            (
                ALT_PRIMARY,
                true,
                Err("boom".to_owned()),
                Some(Action::FirstRegister),
                Some(unavailable("boom")),
            ),
        ],
    });
}
