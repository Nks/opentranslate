use opentranslate_harness::Session;
use serde_json::Value;

const EVENT_HOLA: &str = r#"{"t":"event","name":"quick_translate_text","text":"Hola mundo"}"#;
const EVENT_PRIMERA: &str = r#"{"t":"event","name":"quick_translate_text","text":"Primera"}"#;
const EVENT_SEGUNDA: &str = r#"{"t":"event","name":"quick_translate_text","text":"Segunda"}"#;
const EVENT_BONJOUR: &str =
    r#"{"t":"event","name":"quick_translate_text","text":"Bonjour le monde"}"#;
const REJECTED_ALT_ID_4: &str = concat!(
    r#"{"t":"error","id":4,"category":"unknown","name":"Error","#,
    r#""message":"Primary modifier \"alt\" is not supported for the global quick-translate shortcut","#,
    r#""app_text":"Primary modifier \"alt\" is not supported for the global quick-translate shortcut","#,
    r#""detail":null,"rendered":"[unknown] Error: Primary modifier \"alt\" is not supported for the global quick-translate shortcut"}"#
);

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

fn clipboard_fails(session: &mut Session) {
    silent(session, r#"{"t":"clipboard","fail":true}"#);
}

fn shortcut(
    session: &mut Session,
    id: i64,
    accelerator: &str,
    enabled: bool,
    platform: &str,
) -> Vec<String> {
    ask(
        session,
        &format!(
            r#"{{"t":"shortcut","id":{id},"accelerator":"{accelerator}","enabled":{enabled},"platform":"{platform}"}}"#
        ),
    )
}

fn enable_cmd(session: &mut Session, id: i64, accelerator: &str) {
    assert_eq!(
        shortcut(session, id, accelerator, true, "linux"),
        Vec::<String>::new()
    );
}

fn press(session: &mut Session, id: i64, key: &str, meta: bool) {
    silent(
        session,
        &format!(r#"{{"t":"key","id":{id},"key":"{key}","meta":{meta}}}"#),
    );
}

fn tray(session: &mut Session) -> Vec<String> {
    ask(session, r#"{"t":"tray_quick_translate"}"#)
}

fn settle(session: &mut Session) -> Vec<String> {
    ask(session, r#"{"t":"settle"}"#)
}

fn cmd_double_session(accelerator: &str) -> Session {
    let mut session = Session::new().unwrap();
    pin(&mut session, 1000);
    enable_cmd(&mut session, 1, accelerator);
    clipboard_text(&mut session, "Hola mundo");
    session
}

#[test]
fn single_chord_fires_event_before_settled() {
    let mut session = cmd_double_session("Cmd+C");
    press(&mut session, 2, "C", true);
    assert_eq!(
        settle(&mut session),
        vec![EVENT_HOLA.to_owned(), settled(1)]
    );
}

#[test]
fn two_chords_in_a_row_emit_twice() {
    let mut session = cmd_double_session("Cmd+C+C");
    press(&mut session, 2, "C", true);
    pin(&mut session, 1200);
    press(&mut session, 3, "C", true);
    pin(&mut session, 1400);
    press(&mut session, 4, "C", true);
    pin(&mut session, 1600);
    press(&mut session, 5, "C", true);
    assert_eq!(
        settle(&mut session),
        vec![EVENT_HOLA.to_owned(), EVENT_HOLA.to_owned(), settled(2)]
    );
}

#[test]
fn disabled_shortcut_ignores_every_key() {
    let mut session = Session::new().unwrap();
    pin(&mut session, 1000);
    assert_eq!(
        shortcut(&mut session, 1, "CommandOrControl+C+C", false, "linux"),
        Vec::<String>::new()
    );
    clipboard_text(&mut session, "Hola mundo");
    press(&mut session, 2, "C", true);
    pin(&mut session, 1200);
    press(&mut session, 3, "C", true);
    assert_eq!(settle(&mut session), vec![settled(0)]);
}

#[test]
fn rejected_shortcut_answers_the_registrar_reason_and_keeps_previous() {
    let mut session = cmd_double_session("Cmd+C+C");
    press(&mut session, 2, "C", true);
    pin(&mut session, 1200);
    press(&mut session, 3, "C", true);
    assert_eq!(
        settle(&mut session),
        vec![EVENT_HOLA.to_owned(), settled(1)]
    );
    pin(&mut session, 2000);
    assert_eq!(
        shortcut(&mut session, 4, "Alt+Shift+C+C", true, "linux"),
        vec![REJECTED_ALT_ID_4.to_owned()]
    );
    press(&mut session, 5, "C", true);
    pin(&mut session, 2200);
    press(&mut session, 6, "C", true);
    assert_eq!(
        settle(&mut session),
        vec![EVENT_HOLA.to_owned(), settled(2)]
    );
}

#[test]
fn failed_clipboard_read_emits_nothing_and_is_consumed() {
    let mut session = cmd_double_session("Cmd+C+C");
    clipboard_fails(&mut session);
    press(&mut session, 2, "C", true);
    pin(&mut session, 1200);
    press(&mut session, 3, "C", true);
    assert_eq!(settle(&mut session), vec![settled(0)]);
    pin(&mut session, 2000);
    press(&mut session, 4, "C", true);
    pin(&mut session, 2200);
    press(&mut session, 5, "C", true);
    assert_eq!(
        settle(&mut session),
        vec![EVENT_HOLA.to_owned(), settled(1)]
    );
}

#[test]
fn whitespace_clipboard_emits_nothing() {
    let mut session = cmd_double_session("Cmd+C+C");
    clipboard_text(&mut session, " \n\t ");
    press(&mut session, 2, "C", true);
    pin(&mut session, 1200);
    press(&mut session, 3, "C", true);
    assert_eq!(settle(&mut session), vec![settled(0)]);
}

#[test]
fn clipboard_switches_between_reads() {
    let mut session = cmd_double_session("Cmd+C+C");
    clipboard_text(&mut session, "Primera");
    press(&mut session, 2, "C", true);
    pin(&mut session, 1200);
    press(&mut session, 3, "C", true);
    assert_eq!(
        settle(&mut session),
        vec![EVENT_PRIMERA.to_owned(), settled(1)]
    );
    pin(&mut session, 2000);
    clipboard_text(&mut session, "Segunda");
    press(&mut session, 4, "C", true);
    pin(&mut session, 2200);
    press(&mut session, 5, "C", true);
    assert_eq!(
        settle(&mut session),
        vec![EVENT_SEGUNDA.to_owned(), settled(2)]
    );
    pin(&mut session, 3000);
    clipboard_text(&mut session, "");
    press(&mut session, 6, "C", true);
    pin(&mut session, 3200);
    press(&mut session, 7, "C", true);
    assert_eq!(settle(&mut session), vec![settled(2)]);
}

#[test]
fn tray_reads_at_once_without_a_shortcut_or_clock() {
    let mut session = Session::new().unwrap();
    clipboard_text(&mut session, "Bonjour le monde");
    assert_eq!(tray(&mut session), vec![EVENT_BONJOUR.to_owned()]);
    assert_eq!(settle(&mut session), vec![settled(1)]);
}

#[test]
fn tray_while_disabled_still_reads() {
    let mut session = Session::new().unwrap();
    pin(&mut session, 1000);
    assert_eq!(
        shortcut(&mut session, 1, "Cmd+C+C", false, "linux"),
        Vec::<String>::new()
    );
    clipboard_text(&mut session, "Bonjour le monde");
    assert_eq!(tray(&mut session), vec![EVENT_BONJOUR.to_owned()]);
    assert_eq!(settle(&mut session), vec![settled(1)]);
}

#[test]
fn keys_without_a_shortcut_deliver_nothing() {
    let mut session = Session::new().unwrap();
    pin(&mut session, 1000);
    press(&mut session, 2, "C", true);
    assert_eq!(settle(&mut session), vec![settled(0)]);
}

#[test]
fn an_unmapped_key_never_fires() {
    let mut session = cmd_double_session("Cmd+C+C");
    press(&mut session, 2, "c", true);
    pin(&mut session, 1200);
    press(&mut session, 3, "c", true);
    assert_eq!(settle(&mut session), vec![settled(0)]);
}

#[test]
fn settle_without_any_activity_answers_zero() {
    let mut session = Session::new().unwrap();
    assert_eq!(settle(&mut session), vec![settled(0)]);
}
