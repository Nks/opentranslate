use opentranslate_harness::Session;

const CLOCK: &str = r#"{"t":"clock","ms":1700000000000}"#;
const UUID_A: &str = r#"{"t":"uuid","value":"5f7f0d2a-0000-4000-8000-00000000000a"}"#;

const NO_PINNED_UUID: &str = concat!(
    r#"{"t":"error","id":null,"category":"unknown","name":"Error","#,
    r#""message":"oracle: no pinned uuid","app_text":"oracle: no pinned uuid","#,
    r#""detail":null,"rendered":"[unknown] Error: oracle: no pinned uuid"}"#
);

const ENTRY_A: &str = concat!(
    r#"{"id":"5f7f0d2a-0000-4000-8000-00000000000a","sourceText":"Hello","#,
    r#""translatedText":"Hola","sourceLanguageCode":"en","targetLanguageCode":"es","#,
    r#""provider":"libretranslate","createdAt":"2023-11-14T22:13:20.000Z"}"#
);

const ADD_ARGS: &str = concat!(
    r#"{"sourceText":"Hello","translatedText":"Hola","sourceLanguageCode":"en","#,
    r#""targetLanguageCode":"es","provider":"libretranslate"}"#
);

fn with_id(line: &str, id: i64) -> String {
    line.replace(r#""id":null"#, &format!(r#""id":{id}"#))
}

fn ask(session: &mut Session, line: &str) -> Option<String> {
    session.handle_line(line)
}

fn call(session: &mut Session, id: i64, channel: &str, args: &str) -> Option<String> {
    ask(
        session,
        &format!(r#"{{"t":"call","id":{id},"channel":"{channel}","args":{args}}}"#),
    )
}

fn result_null(id: i64) -> String {
    format!(r#"{{"t":"result","id":{id},"result":null}}"#)
}

#[test]
fn disabled_history_add_answers_null_with_nothing_pinned() {
    let mut session = Session::new().unwrap();
    assert_eq!(
        call(&mut session, 1, "history:toggle", r#"{"enabled":false}"#),
        Some(result_null(1))
    );
    assert_eq!(
        call(&mut session, 2, "history:add", ADD_ARGS),
        Some(result_null(2))
    );
    assert_eq!(
        ask(&mut session, r#"{"t":"dump","id":3,"what":"history"}"#),
        Some(r#"{"t":"dump","id":3,"what":"history","data":[]}"#.to_owned())
    );
}

#[test]
fn reenabled_history_add_refuses_the_missing_uuid_again() {
    let mut session = Session::new().unwrap();
    ask(&mut session, CLOCK);
    assert_eq!(
        call(&mut session, 1, "history:toggle", r#"{"enabled":false}"#),
        Some(result_null(1))
    );
    assert_eq!(
        call(&mut session, 2, "history:add", ADD_ARGS),
        Some(result_null(2))
    );
    assert_eq!(
        call(&mut session, 3, "history:toggle", r#"{"enabled":true}"#),
        Some(result_null(3))
    );
    assert_eq!(
        call(&mut session, 4, "history:add", ADD_ARGS),
        Some(with_id(NO_PINNED_UUID, 4))
    );
}

#[test]
fn disabled_history_add_leaves_the_queued_uuid_behind() {
    let mut session = Session::new().unwrap();
    ask(&mut session, CLOCK);
    assert_eq!(
        call(&mut session, 1, "history:toggle", r#"{"enabled":false}"#),
        Some(result_null(1))
    );
    ask(&mut session, UUID_A);
    assert_eq!(
        call(&mut session, 2, "history:add", ADD_ARGS),
        Some(result_null(2))
    );
    assert_eq!(
        call(&mut session, 3, "history:toggle", r#"{"enabled":true}"#),
        Some(result_null(3))
    );
    assert_eq!(
        call(&mut session, 4, "history:add", ADD_ARGS),
        Some(format!(r#"{{"t":"result","id":4,"result":{ENTRY_A}}}"#))
    );
}
