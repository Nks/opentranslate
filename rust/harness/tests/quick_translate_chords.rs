use opentranslate_harness::Session;
use serde_json::Value;

const EVENT_HOLA: &str = r#"{"t":"event","name":"quick_translate_text","text":"Hola mundo"}"#;

fn settled(events: u64) -> String {
    format!(r#"{{"t":"settled","events":{events}}}"#)
}

fn ask(session: &mut Session, line: &str) -> Vec<String> {
    let mut transcript: Vec<String> = Vec::new();
    if let Some(response) = session.handle_line(line) {
        transcript.extend(response.split('\n').map(str::to_owned));
    }
    transcript.extend(session.take_loose_lines());
    transcript
}

fn silent(session: &mut Session, line: &str) {
    assert_eq!(ask(session, line), Vec::<String>::new(), "line: {line}");
}

fn pin(session: &mut Session, ms: i64) {
    silent(session, &format!(r#"{{"t":"clock","ms":{ms}}}"#));
}

fn clipboard_text(session: &mut Session, text: &str) {
    let payload = Value::String(text.to_owned());
    silent(session, &format!(r#"{{"t":"clipboard","text":{payload}}}"#));
}

fn press_flags(session: &mut Session, id: i64, key: &str, meta: bool, ctrl: bool, shift: bool) {
    silent(
        session,
        &format!(
            r#"{{"t":"key","id":{id},"key":"{key}","meta":{meta},"ctrl":{ctrl},"alt":false,"shift":{shift}}}"#
        ),
    );
}

fn press(session: &mut Session, id: i64, key: &str, meta: bool, ctrl: bool) {
    press_flags(session, id, key, meta, ctrl, false);
}

fn settle(session: &mut Session) -> Vec<String> {
    ask(session, r#"{"t":"settle"}"#)
}

fn cmd_double_session() -> Session {
    let mut session = Session::new().unwrap();
    pin(&mut session, 1000);
    silent(
        &mut session,
        r#"{"t":"shortcut","id":1,"accelerator":"Cmd+C+C","enabled":true,"platform":"linux"}"#,
    );
    clipboard_text(&mut session, "Hola mundo");
    session
}

#[test]
fn double_chord_needs_the_second_press_inside_the_window() {
    let mut session = cmd_double_session();
    press(&mut session, 2, "C", true, false);
    assert_eq!(settle(&mut session), vec![settled(0)]);
    pin(&mut session, 1200);
    press(&mut session, 3, "C", true, false);
    assert_eq!(
        settle(&mut session),
        vec![EVENT_HOLA.to_owned(), settled(1)]
    );
}

#[test]
fn double_chord_at_exactly_the_window_fires() {
    let mut session = cmd_double_session();
    press(&mut session, 2, "C", true, false);
    pin(&mut session, 1500);
    press(&mut session, 3, "C", true, false);
    assert_eq!(
        settle(&mut session),
        vec![EVENT_HOLA.to_owned(), settled(1)]
    );
}

#[test]
fn double_chord_one_millisecond_beyond_the_window_starts_fresh() {
    let mut session = cmd_double_session();
    press(&mut session, 2, "C", true, false);
    pin(&mut session, 1501);
    press(&mut session, 3, "C", true, false);
    assert_eq!(settle(&mut session), vec![settled(0)]);
    pin(&mut session, 1801);
    press(&mut session, 4, "C", true, false);
    assert_eq!(
        settle(&mut session),
        vec![EVENT_HOLA.to_owned(), settled(1)]
    );
}

#[test]
fn same_millisecond_press_does_not_fire_and_taps_fresh() {
    let mut session = cmd_double_session();
    press(&mut session, 2, "C", true, false);
    press(&mut session, 3, "C", true, false);
    assert_eq!(settle(&mut session), vec![settled(0)]);
    pin(&mut session, 1100);
    press(&mut session, 4, "C", true, false);
    assert_eq!(
        settle(&mut session),
        vec![EVENT_HOLA.to_owned(), settled(1)]
    );
}

#[test]
fn press_without_the_modifier_neither_fires_nor_resets() {
    let mut session = cmd_double_session();
    press(&mut session, 2, "C", true, false);
    pin(&mut session, 1200);
    press(&mut session, 3, "C", false, false);
    pin(&mut session, 1400);
    press(&mut session, 4, "C", true, false);
    assert_eq!(
        settle(&mut session),
        vec![EVENT_HOLA.to_owned(), settled(1)]
    );
}

#[test]
fn a_different_key_between_presses_neither_fires_nor_resets() {
    let mut session = cmd_double_session();
    press(&mut session, 2, "C", true, false);
    pin(&mut session, 1200);
    press(&mut session, 3, "D", true, false);
    pin(&mut session, 1300);
    press(&mut session, 4, "C", true, false);
    assert_eq!(
        settle(&mut session),
        vec![EVENT_HOLA.to_owned(), settled(1)]
    );
}

#[test]
fn shift_is_ignored_by_the_observer() {
    let mut session = cmd_double_session();
    press_flags(&mut session, 2, "C", true, false, true);
    pin(&mut session, 1200);
    press_flags(&mut session, 3, "C", true, false, true);
    assert_eq!(
        settle(&mut session),
        vec![EVENT_HOLA.to_owned(), settled(1)]
    );
}

#[test]
fn ctrl_resolves_from_command_or_control_on_the_core_platform() {
    let mut session = Session::new().unwrap();
    pin(&mut session, 1000);
    silent(
        &mut session,
        r#"{"t":"shortcut","id":1,"accelerator":"CommandOrControl+C+C","enabled":true,"platform":"linux"}"#,
    );
    clipboard_text(&mut session, "Hola mundo");
    press(&mut session, 2, "C", false, true);
    pin(&mut session, 1200);
    press(&mut session, 3, "C", false, true);
    assert_eq!(
        settle(&mut session),
        vec![EVENT_HOLA.to_owned(), settled(1)]
    );
    pin(&mut session, 2000);
    press(&mut session, 4, "C", true, false);
    pin(&mut session, 2200);
    press(&mut session, 5, "C", true, false);
    assert_eq!(settle(&mut session), vec![settled(1)]);
}
