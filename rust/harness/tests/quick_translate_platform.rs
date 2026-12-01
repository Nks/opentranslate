use opentranslate_harness::Session;
use serde_json::Value;

const EVENT_HOLA: &str = r#"{"t":"event","name":"quick_translate_text","text":"Hola"}"#;
const INVALID_WITH_NULL_ID: &str = concat!(
    r#"{"t":"error","id":null,"category":"unknown","name":"Error","#,
    r#""message":"oracle: invalid request line","app_text":"oracle: invalid request line","#,
    r#""detail":null,"rendered":"[unknown] Error: oracle: invalid request line"}"#
);

fn invalid(id: &str) -> String {
    INVALID_WITH_NULL_ID.replace(r#""id":null"#, &format!(r#""id":{id}"#))
}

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

fn platform(session: &mut Session, name: &str) -> Vec<String> {
    ask(
        session,
        &format!(r#"{{"t":"platform","platform":"{name}"}}"#),
    )
}

fn shortcut(session: &mut Session, id: i64, enabled: bool, platform_name: &str) -> Vec<String> {
    ask(
        session,
        &format!(
            r#"{{"t":"shortcut","id":{id},"accelerator":"CommandOrControl+C+C","enabled":{enabled},"platform":"{platform_name}"}}"#
        ),
    )
}

fn press(session: &mut Session, id: i64, meta: bool, ctrl: bool) {
    silent(
        session,
        &format!(
            r#"{{"t":"key","id":{id},"key":"C","meta":{meta},"ctrl":{ctrl},"alt":false,"shift":false}}"#
        ),
    );
}

fn settle(session: &mut Session) -> Vec<String> {
    ask(session, r#"{"t":"settle"}"#)
}

#[test]
fn platform_line_boots_the_core_on_darwin_where_command_or_control_is_meta() {
    let mut session = Session::new().unwrap();
    assert_eq!(platform(&mut session, "darwin"), Vec::<String>::new());
    pin(&mut session, 1000);
    assert_eq!(
        shortcut(&mut session, 1, true, "darwin"),
        Vec::<String>::new()
    );
    clipboard_text(&mut session, "Hola");
    press(&mut session, 2, true, false);
    pin(&mut session, 1200);
    press(&mut session, 3, true, false);
    assert_eq!(
        settle(&mut session),
        vec![EVENT_HOLA.to_owned(), settled(1)]
    );
    pin(&mut session, 2000);
    press(&mut session, 4, false, true);
    pin(&mut session, 2200);
    press(&mut session, 5, false, true);
    assert_eq!(settle(&mut session), vec![settled(1)]);
}

#[test]
fn platform_line_after_the_first_line_is_rejected() {
    let mut session = Session::new().unwrap();
    pin(&mut session, 1000);
    assert_eq!(
        ask(
            &mut session,
            r#"{"t":"platform","id":1,"platform":"darwin"}"#
        ),
        vec![invalid("1")]
    );
    assert_eq!(settle(&mut session), vec![settled(0)]);
}

#[test]
fn second_platform_line_is_rejected() {
    let mut session = Session::new().unwrap();
    assert_eq!(platform(&mut session, "darwin"), Vec::<String>::new());
    assert_eq!(
        ask(
            &mut session,
            r#"{"t":"platform","id":1,"platform":"linux"}"#
        ),
        vec![invalid("1")]
    );
    pin(&mut session, 1000);
    assert_eq!(
        shortcut(&mut session, 2, true, "darwin"),
        Vec::<String>::new()
    );
    clipboard_text(&mut session, "Hola");
    press(&mut session, 3, true, false);
    pin(&mut session, 1200);
    press(&mut session, 4, true, false);
    assert_eq!(
        settle(&mut session),
        vec![EVENT_HOLA.to_owned(), settled(1)]
    );
}

#[test]
fn platform_line_rejects_unknown_values_and_non_strings() {
    let mut session = Session::new().unwrap();
    assert_eq!(
        ask(
            &mut session,
            r#"{"t":"platform","id":1,"platform":"win32"}"#
        ),
        vec![invalid("1")]
    );
    assert_eq!(
        ask(&mut session, r#"{"t":"platform","id":2,"platform":5}"#),
        vec![invalid("2")]
    );
    assert_eq!(
        ask(&mut session, r#"{"t":"platform","id":3}"#),
        vec![invalid("3")]
    );
    assert_eq!(
        ask(
            &mut session,
            r#"{"t":"platform","id":4,"platform":"linux"}"#
        ),
        vec![invalid("4")]
    );
    assert_eq!(settle(&mut session), vec![settled(0)]);
}

#[test]
fn shortcut_platform_mismatch_is_rejected_and_the_core_stays_unapplied() {
    let mut session = Session::new().unwrap();
    assert_eq!(platform(&mut session, "darwin"), Vec::<String>::new());
    assert_eq!(shortcut(&mut session, 1, true, "linux"), vec![invalid("1")]);
    assert_eq!(shortcut(&mut session, 2, true, "win32"), vec![invalid("2")]);
    pin(&mut session, 1000);
    press(&mut session, 3, true, false);
    assert_eq!(settle(&mut session), vec![settled(0)]);
    assert_eq!(
        shortcut(&mut session, 4, true, "darwin"),
        Vec::<String>::new()
    );
    clipboard_text(&mut session, "Hola");
    press(&mut session, 5, true, false);
    pin(&mut session, 1200);
    press(&mut session, 6, true, false);
    assert_eq!(
        settle(&mut session),
        vec![EVENT_HOLA.to_owned(), settled(1)]
    );
}

#[test]
fn shortcut_without_platform_field_takes_the_case_platform() {
    let mut session = Session::new().unwrap();
    assert_eq!(platform(&mut session, "darwin"), Vec::<String>::new());
    silent(
        &mut session,
        r#"{"t":"shortcut","accelerator":"CommandOrControl+C","enabled":true}"#,
    );
    pin(&mut session, 1000);
    clipboard_text(&mut session, "Hola");
    press(&mut session, 2, true, false);
    assert_eq!(
        settle(&mut session),
        vec![EVENT_HOLA.to_owned(), settled(1)]
    );
    press(&mut session, 3, false, true);
    assert_eq!(settle(&mut session), vec![settled(1)]);
}
