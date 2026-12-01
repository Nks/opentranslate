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

fn pinned_session() -> Session {
    let mut session = Session::new().unwrap();
    ask(&mut session, CLOCK);
    ask(&mut session, UUID_A);
    session
}

#[test]
fn secrets_set_and_test_round_trip_with_pinned_clock() {
    let mut session = pinned_session();
    assert_eq!(
        call(
            &mut session,
            1,
            "secrets:set",
            r#"{"providerId":"libretranslate","secret":"s3cr3t-value"}"#
        ),
        Some(r#"{"t":"result","id":1,"result":{"stored":true,"ephemeral":false}}"#.to_owned())
    );
    let tested = call(
        &mut session,
        2,
        "secrets:test",
        r#"{"providerId":"libretranslate"}"#,
    )
    .unwrap();
    assert_eq!(
        tested,
        r#"{"t":"result","id":2,"result":{"present":true,"lastUpdated":"2023-11-14T22:13:20.000Z"}}"#
    );
    assert!(!tested.contains("s3cr3t-value"));
    assert!(
        !session
            .take_loose_lines()
            .iter()
            .any(|line| line.contains("s3cr3t-value"))
    );
}

#[test]
fn secrets_test_absent_reports_null_last_updated() {
    let mut session = pinned_session();
    assert_eq!(
        call(
            &mut session,
            3,
            "secrets:test",
            r#"{"providerId":"libretranslate"}"#
        ),
        Some(r#"{"t":"result","id":3,"result":{"present":false,"lastUpdated":null}}"#.to_owned())
    );
}

#[test]
fn secrets_channels_reject_unknown_provider_ids() {
    let mut session = pinned_session();
    let response = call(
        &mut session,
        4,
        "secrets:set",
        r#"{"providerId":"bogus","secret":"x"}"#,
    )
    .unwrap();
    assert!(response.contains(r#""message":"Unknown provider: bogus""#));
    let tested = call(&mut session, 5, "secrets:test", r#"{"providerId":"bogus"}"#).unwrap();
    assert!(tested.contains(r#""message":"Unknown provider: bogus""#));
}

#[test]
fn secrets_set_with_empty_secret_removes_like_the_core_answers() {
    let mut session = pinned_session();
    call(
        &mut session,
        6,
        "secrets:set",
        r#"{"providerId":"libretranslate","secret":"keep"}"#,
    )
    .unwrap();
    assert_eq!(
        call(
            &mut session,
            7,
            "secrets:set",
            r#"{"providerId":"libretranslate","secret":"  "}"#
        ),
        Some(r#"{"t":"result","id":7,"result":{"stored":false,"ephemeral":false}}"#.to_owned())
    );
    assert_eq!(
        call(
            &mut session,
            8,
            "secrets:test",
            r#"{"providerId":"libretranslate"}"#
        ),
        Some(r#"{"t":"result","id":8,"result":{"present":false,"lastUpdated":null}}"#.to_owned())
    );
}

#[test]
fn secrets_set_rejects_non_string_secret_in_persisted_mode() {
    let mut session = pinned_session();
    let response = call(
        &mut session,
        9,
        "secrets:set",
        r#"{"providerId":"libretranslate","secret":42}"#,
    )
    .unwrap();
    assert!(response.contains(r#""category":"unknown","name":"TypeError""#));
    assert!(response.contains("safeStorage.encryptString requires a string"));
}

#[test]
fn ephemeral_vault_reports_ephemeral_and_keeps_nothing_on_disk() {
    let mut session = Session::new().unwrap();
    ask(
        &mut session,
        r#"{"t":"vault_encrypt_available","value":false}"#,
    );
    ask(&mut session, CLOCK);
    assert_eq!(
        call(
            &mut session,
            1,
            "secrets:set",
            r#"{"providerId":"libretranslate","secret":"abc"}"#
        ),
        Some(r#"{"t":"result","id":1,"result":{"stored":true,"ephemeral":true}}"#.to_owned())
    );
    let tested = call(
        &mut session,
        2,
        "secrets:test",
        r#"{"providerId":"libretranslate"}"#,
    )
    .unwrap();
    assert!(tested.contains(r#""present":true,"lastUpdated":"2023-11-14T22:13:20.000Z""#));
    assert!(!tested.contains("abc"));
    assert_eq!(
        ask(&mut session, r#"{"t":"dump","id":3,"what":"secrets"}"#),
        Some(r#"{"t":"dump","id":3,"what":"secrets","data":null}"#.to_owned())
    );
}

#[test]
fn secrets_set_without_pinned_clock_answers_no_pinned_clock() {
    let mut session = Session::new().unwrap();
    assert_eq!(
        call(
            &mut session,
            1,
            "secrets:set",
            r#"{"providerId":"libretranslate","secret":"x"}"#
        ),
        Some(with_id(NO_PINNED_CLOCK, 1))
    );
}

#[test]
fn history_add_without_uuid_answers_no_pinned_uuid() {
    let mut session = Session::new().unwrap();
    ask(&mut session, CLOCK);
    assert_eq!(
        call(&mut session, 1, "history:add", ADD_ARGS),
        Some(with_id(NO_PINNED_UUID, 1))
    );
}

#[test]
fn history_add_without_anything_pinned_answers_uuid_first() {
    let mut session = Session::new().unwrap();
    assert_eq!(
        call(&mut session, 1, "history:add", ADD_ARGS),
        Some(with_id(NO_PINNED_UUID, 1))
    );
}

#[test]
fn history_channels_flow() {
    let mut session = pinned_session();
    ask(
        &mut session,
        r#"{"t":"uuid","value":"6a8a1e3b-0000-4000-8000-00000000000b"}"#,
    );
    let added = call(&mut session, 1, "history:add", ADD_ARGS).unwrap();
    assert_eq!(
        added,
        format!(r#"{{"t":"result","id":1,"result":{ENTRY_A}}}"#)
    );
    let listed = call(&mut session, 2, "history:list", "{}").unwrap();
    assert_eq!(
        listed,
        format!(r#"{{"t":"result","id":2,"result":[{ENTRY_A}]}}"#)
    );
    let searched = call(&mut session, 3, "history:search", r#"{"query":"Hola"}"#).unwrap();
    assert!(searched.contains("Hola"));
    let deleted = call(
        &mut session,
        4,
        "history:delete",
        r#"{"id":"5f7f0d2a-0000-4000-8000-00000000000a"}"#,
    )
    .unwrap();
    assert_eq!(deleted, r#"{"t":"result","id":4,"result":null}"#);
    let after_delete = call(&mut session, 5, "history:list", "{}").unwrap();
    assert_eq!(after_delete, r#"{"t":"result","id":5,"result":[]}"#);
    assert_eq!(
        call(&mut session, 6, "history:clear", "null"),
        Some(r#"{"t":"result","id":6,"result":null}"#.to_owned())
    );
    assert_eq!(
        call(&mut session, 7, "history:toggle", r#"{"enabled":false}"#),
        Some(r#"{"t":"result","id":7,"result":null}"#.to_owned())
    );
    assert_eq!(
        call(&mut session, 8, "history:add", ADD_ARGS),
        Some(r#"{"t":"result","id":8,"result":null}"#.to_owned())
    );
    assert_eq!(
        call(&mut session, 9, "history:delete", r#"{"id":null}"#),
        Some(r#"{"t":"result","id":9,"result":null}"#.to_owned())
    );
}

#[test]
fn history_toggle_rejects_non_boolean() {
    let mut session = pinned_session();
    let response = call(&mut session, 1, "history:toggle", r#"{"enabled":"yes"}"#).unwrap();
    assert!(response.contains(r#""message":"Invalid settings update at app.historyEnabled: "#));
    assert!(response.contains(r#""app_text":"Invalid settings update at app.historyEnabled: ""#));
}
