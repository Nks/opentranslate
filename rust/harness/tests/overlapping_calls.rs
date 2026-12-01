use opentranslate_harness::Session;

const CLOCK: &str = r#"{"t":"clock","ms":1700000000000}"#;

const TRANSLATE_ROUTES: &str = concat!(
    r#"[{"match":"GET /languages","status":200,"body":"#,
    r#"[{"code":"en","name":"English"},{"code":"es","name":"Spanish"}]},"#,
    r#"{"match":"GET /frontend/settings","status":200,"body":{}},"#,
    r#"{"match":"POST /translate","status":200,"delay_ms":300,"times":1,"body":{"translatedText":"Hola"}},"#,
    r#"{"match":"POST /translate","status":200,"times":1,"body":{"translatedText":"Adios"}}]"#
);

fn ask(session: &mut Session, line: &str) -> Option<String> {
    session.handle_line(line)
}

fn call(session: &mut Session, id: i64, channel: &str, args: &str) -> Option<String> {
    ask(
        session,
        &format!(r#"{{"t":"call","id":{id},"channel":"{channel}","args":{args}}}"#),
    )
}

fn start(session: &mut Session, id: i64, channel: &str, args: &str) {
    ask(
        session,
        &format!(r#"{{"t":"start","id":{id},"channel":"{channel}","args":{args}}}"#),
    );
}

fn wait(session: &mut Session, id: i64) -> String {
    ask(session, &format!(r#"{{"t":"wait","id":{id}}}"#)).unwrap()
}

fn translate_args(text: &str) -> String {
    format!(r#"{{"text":"{text}","source":{{"mode":"auto"}},"targetLanguage":"es"}}"#)
}

fn session_with_fake() -> Session {
    let mut session = Session::new().unwrap();
    ask(&mut session, CLOCK);
    let fake_line = format!(r#"{{"t":"fake","routes":{TRANSLATE_ROUTES}}}"#);
    assert_eq!(
        ask(&mut session, &fake_line),
        None,
        "the fake line must start the fake, line was {fake_line}"
    );
    let switched = call(
        &mut session,
        1,
        "provider:switch",
        r#"{"providerId":"libretranslate"}"#,
    )
    .unwrap();
    assert!(
        switched.contains(r#""error":null"#),
        "switch was: {switched}"
    );
    session
}

#[test]
fn overlapping_started_calls_attribute_their_http_lines_by_call() {
    let mut session = session_with_fake();
    start(
        &mut session,
        10,
        "translation:translate",
        &translate_args("First"),
    );
    start(
        &mut session,
        11,
        "translation:translate",
        &translate_args("Second"),
    );
    let second = wait(&mut session, 11);
    let first = wait(&mut session, 10);
    assert_call_effect_lines(&second, 11, "Second");
    assert_call_effect_lines(&first, 10, "First");
    let second_lines: Vec<&str> = second.split('\n').collect();
    let first_lines: Vec<&str> = first.split('\n').collect();
    assert!(
        second_lines[2].starts_with(r#"{"t":"result","id":11,"result":{"translatedText""#),
        "second was: {second}"
    );
    assert_eq!(
        first_lines[2], r#"{"t":"result","id":10,"result":null}"#,
        "the older translate is superseded: {first}"
    );
}

fn assert_call_effect_lines(response: &str, id: i64, text: &str) {
    let lines: Vec<&str> = response.split('\n').collect();
    assert_eq!(lines.len(), 3, "response was: {response}");
    assert!(
        lines[0].starts_with(&format!(
            r#"{{"t":"vault_read","id":{id},"provider_id":"libretranslate","field":"apiKey"}}"#
        )),
        "line was: {}",
        lines[0]
    );
    assert!(
        lines[1].starts_with(&format!(r#"{{"t":"http","id":{id},"#))
            && lines[1].contains(&format!("q={text}")),
        "line was: {}",
        lines[1]
    );
}

#[test]
fn a_superseded_translate_resolves_null_after_its_request_completes() {
    let mut session = session_with_fake();
    start(
        &mut session,
        10,
        "translation:translate",
        &translate_args("First"),
    );
    let second = call(
        &mut session,
        11,
        "translation:translate",
        &translate_args("Second"),
    )
    .unwrap();
    assert!(
        second.contains(r#""t":"result","id":11,"result":{"translatedText""#),
        "second was: {second}"
    );
    let first = wait(&mut session, 10);
    let first_lines: Vec<&str> = first.split('\n').collect();
    assert_eq!(first_lines.len(), 3, "first was: {first}");
    assert!(first_lines[1].contains("q=First"));
    assert_eq!(first_lines[2], r#"{"t":"result","id":10,"result":null}"#);
}

#[test]
fn a_cancelled_translate_resolves_null_and_keeps_its_http_line() {
    let mut session = session_with_fake();
    start(
        &mut session,
        10,
        "translation:translate",
        &translate_args("First"),
    );
    let cancelled = call(&mut session, 11, "translation:cancel", "null").unwrap();
    assert_eq!(cancelled, r#"{"t":"result","id":11,"result":null}"#);
    let first = wait(&mut session, 10);
    let first_lines: Vec<&str> = first.split('\n').collect();
    assert_eq!(first_lines.len(), 3, "first was: {first}");
    assert!(
        first_lines[1].starts_with(r#"{"t":"http","id":10,"#) && first_lines[1].contains("q=First"),
        "line was: {}",
        first_lines[1]
    );
    assert_eq!(first_lines[2], r#"{"t":"result","id":10,"result":null}"#);
}

#[test]
fn a_switch_during_an_in_flight_translate_is_attributed_to_its_own_call() {
    let mut session = session_with_fake();
    start(
        &mut session,
        10,
        "translation:translate",
        &translate_args("First"),
    );
    let switched = call(
        &mut session,
        11,
        "provider:switch",
        r#"{"providerId":"libretranslate"}"#,
    )
    .unwrap();
    let switched_lines: Vec<&str> = switched.split('\n').collect();
    assert_eq!(switched_lines.len(), 3, "switched was: {switched}");
    assert!(switched_lines[0].starts_with(r#"{"t":"http","id":11,"#));
    assert!(switched_lines[1].starts_with(r#"{"t":"http","id":11,"#));
    let first = wait(&mut session, 10);
    let first_lines: Vec<&str> = first.split('\n').collect();
    assert_eq!(first_lines.len(), 3, "first was: {first}");
    assert!(first_lines[1].starts_with(r#"{"t":"http","id":10,"#));
}
