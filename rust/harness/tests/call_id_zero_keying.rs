use opentranslate_harness::Session;

const INVALID: &str = concat!(
    r#"{"t":"error","id":null,"category":"unknown","name":"Error","#,
    r#""message":"oracle: invalid request line","app_text":"oracle: invalid request line","#,
    r#""detail":null,"rendered":"[unknown] Error: oracle: invalid request line"}"#
);

const LIST_EMPTY: &str = r#"{"t":"result","id":0,"result":[]}"#;

fn ask(session: &mut Session, line: &str) -> Option<String> {
    session.handle_line(line)
}

fn with_zero_id(line: &str) -> String {
    line.replace(r#""id":null"#, r#""id":0"#)
}

fn start(session: &mut Session, id: &str) -> Option<String> {
    ask(
        session,
        &format!(r#"{{"t":"start","id":{id},"channel":"history:list","args":null}}"#),
    )
}

fn wait(session: &mut Session, id: &str) -> Option<String> {
    ask(session, &format!(r#"{{"t":"wait","id":{id}}}"#))
}

#[test]
fn negative_zero_start_id_is_waitable_under_zero() {
    let mut session = Session::new().unwrap();
    assert_eq!(start(&mut session, "-0.0"), None);
    assert_eq!(wait(&mut session, "0"), Some(LIST_EMPTY.to_owned()));
}

#[test]
fn zero_start_id_is_waitable_under_negative_zero() {
    let mut session = Session::new().unwrap();
    assert_eq!(start(&mut session, "0"), None);
    assert_eq!(wait(&mut session, "-0.0"), Some(LIST_EMPTY.to_owned()));
}

#[test]
fn zero_and_negative_zero_are_one_started_call_key() {
    let mut session = Session::new().unwrap();
    assert_eq!(start(&mut session, "0"), None);
    assert_eq!(start(&mut session, "-0.0"), Some(with_zero_id(INVALID)));
    assert_eq!(wait(&mut session, "0"), Some(LIST_EMPTY.to_owned()));
}

#[test]
fn draining_a_started_call_frees_the_zero_key() {
    let mut session = Session::new().unwrap();
    assert_eq!(start(&mut session, "-0.0"), None);
    assert_eq!(wait(&mut session, "-0.0"), Some(LIST_EMPTY.to_owned()));
    assert_eq!(wait(&mut session, "0"), Some(with_zero_id(INVALID)));
}
