use opentranslate_harness::Session;

const CLOCK: &str = r#"{"t":"clock","ms":1700000000000}"#;
const UUID_A: &str = r#"{"t":"uuid","value":"5f7f0d2a-0000-4000-8000-00000000000a"}"#;

const NO_PINNED_CLOCK: &str = concat!(
    r#"{"t":"error","id":null,"category":"unknown","name":"Error","#,
    r#""message":"oracle: no pinned clock","app_text":"oracle: no pinned clock","#,
    r#""detail":null,"rendered":"[unknown] Error: oracle: no pinned clock"}"#
);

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

fn dump(session: &mut Session, id: i64, what: &str) -> Option<String> {
    ask(
        session,
        &format!(r#"{{"t":"dump","id":{id},"what":"{what}"}}"#),
    )
}

fn dump_line(id: i64, what: &str, data: &str) -> String {
    format!(r#"{{"t":"dump","id":{id},"what":"{what}","data":{data}}}"#)
}

#[test]
fn refused_history_add_writes_no_row_or_file() {
    let mut session = Session::new().unwrap();
    ask(&mut session, CLOCK);
    assert_eq!(
        call(&mut session, 1, "history:add", ADD_ARGS),
        Some(with_id(NO_PINNED_UUID, 1))
    );
    assert_eq!(
        dump(&mut session, 2, "history"),
        Some(dump_line(2, "history", "[]"))
    );
    assert_eq!(
        dump(&mut session, 3, "settings"),
        Some(dump_line(3, "settings", "null"))
    );
    assert_eq!(
        dump(&mut session, 4, "secrets"),
        Some(dump_line(4, "secrets", "null"))
    );
}

#[test]
fn refused_secrets_set_stores_nothing_and_writes_no_file() {
    let mut session = Session::new().unwrap();
    let refused = call(
        &mut session,
        1,
        "secrets:set",
        r#"{"providerId":"libretranslate","secret":"never-stored"}"#,
    );
    assert_eq!(refused, Some(with_id(NO_PINNED_CLOCK, 1)));
    ask(&mut session, CLOCK);
    assert_eq!(
        call(
            &mut session,
            2,
            "secrets:test",
            r#"{"providerId":"libretranslate"}"#
        ),
        Some(r#"{"t":"result","id":2,"result":{"present":false,"lastUpdated":null}}"#.to_owned())
    );
    assert_eq!(
        dump(&mut session, 3, "secrets"),
        Some(dump_line(3, "secrets", "null"))
    );
    assert!(!session.data_root().join("secrets.json").exists());
}

#[test]
fn refused_history_add_consumes_the_queued_uuid_like_the_oracle() {
    let mut session = Session::new().unwrap();
    ask(&mut session, UUID_A);
    assert_eq!(
        call(&mut session, 1, "history:add", ADD_ARGS),
        Some(with_id(NO_PINNED_CLOCK, 1))
    );
    ask(&mut session, CLOCK);
    assert_eq!(
        call(&mut session, 2, "history:add", ADD_ARGS),
        Some(with_id(NO_PINNED_UUID, 2))
    );
    ask(&mut session, UUID_A);
    assert_eq!(
        call(&mut session, 3, "history:add", ADD_ARGS),
        Some(format!(r#"{{"t":"result","id":3,"result":{ENTRY_A}}}"#))
    );
}
