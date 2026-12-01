use opentranslate_harness::Session;

const CLOCK: &str = r#"{"t":"clock","ms":1700000000000}"#;
const DEAD_ENDPOINT: &str = "http://127.0.0.1:59999";

fn ask(session: &mut Session, line: &str) -> Option<String> {
    session.handle_line(line)
}

fn call(session: &mut Session, id: i64, channel: &str, args: &str) -> Option<String> {
    ask(
        session,
        &format!(r#"{{"t":"call","id":{id},"channel":"{channel}","args":{args}}}"#),
    )
}

#[test]
fn a_libretranslate_request_without_a_running_fake_is_blocked_at_once() {
    let mut session = Session::new().unwrap();
    ask(&mut session, CLOCK);
    call(
        &mut session,
        1,
        "settings:update",
        &format!(r#"{{"providers":{{"libretranslate":{{"endpoint":"{DEAD_ENDPOINT}"}}}}}}"#),
    )
    .unwrap();
    let switched = call(
        &mut session,
        2,
        "provider:switch",
        r#"{"providerId":"libretranslate"}"#,
    )
    .unwrap();
    assert!(
        switched.contains("oracle: outbound request blocked: 127.0.0.1"),
        "switch was: {switched}"
    );
}

#[test]
fn a_google_request_without_a_running_fake_is_blocked_with_its_google_host() {
    let mut session = Session::new().unwrap();
    ask(&mut session, CLOCK);
    call(
        &mut session,
        1,
        "settings:update",
        r#"{"providers":{"google":{"authMode":"api-key","apiKey":"test-key"}}}"#,
    )
    .unwrap();
    let switched = call(
        &mut session,
        2,
        "provider:switch",
        r#"{"providerId":"google"}"#,
    )
    .unwrap();
    assert!(
        switched.contains("oracle: outbound request blocked: translation.googleapis.com"),
        "switch was: {switched}"
    );
}
