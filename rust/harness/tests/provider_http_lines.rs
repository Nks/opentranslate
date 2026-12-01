use std::io::{Read, Write};
use std::net::TcpStream;

use opentranslate_harness::Session;

const CLOCK: &str = r#"{"t":"clock","ms":1700000000000}"#;
const NO_ADAPTER_DETECT: &str = "no active provider adapter \u{2014} call setAdapter before detect";

const LIBRE_ROUTES: &str = concat!(
    r#"[{"match":"GET /languages","status":200,"body":"#,
    r#"[{"code":"en","name":"English"},{"code":"es","name":"Spanish"}]},"#,
    r#"{"match":"GET /frontend/settings","status":200,"body":{"supportsDocuments":false}}]"#
);

const GOOGLE_ROUTES: &str = concat!(
    r#"[{"match":"GET /language/translate/v2/languages","status":200,"body":"#,
    r#"{"data":{"languages":[{"language":"en","name":"English"},{"language":"es","name":"Spanish"}]}}},"#,
    r#"{"match":"POST /language/translate/v2","status":200,"body":"#,
    r#"{"data":{"translations":[{"translatedText":"Hola"}]}}}]"#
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

fn fake(session: &mut Session, routes: &str) -> Option<String> {
    let line = format!(r#"{{"t":"fake","routes":{routes}}}"#);
    let response = ask(session, &line);
    assert_eq!(response, None, "fake line failed, line was: {line}");
    response
}

fn fake_host(session: &Session) -> String {
    let origin = session.fake_origin().expect("fake started");
    origin.strip_prefix("http://").unwrap_or(&origin).to_owned()
}

#[test]
fn fake_line_answers_nothing_and_points_the_libretranslate_endpoint_at_the_fake() {
    let mut session = Session::new().unwrap();
    ask(&mut session, CLOCK);
    assert_eq!(fake(&mut session, LIBRE_ROUTES), None);
    let host = fake_host(&session);
    let dump = ask(&mut session, r#"{"t":"dump","id":1,"what":"settings"}"#).unwrap();
    assert!(
        dump.contains(&format!(r#""endpoint":"http://{host}""#)),
        "dump was: {dump}"
    );
}

#[test]
fn switch_writes_http_lines_before_its_result_attributed_by_call() {
    let mut session = Session::new().unwrap();
    ask(&mut session, CLOCK);
    fake(&mut session, LIBRE_ROUTES);
    let host = fake_host(&session);
    let response = call(
        &mut session,
        3,
        "provider:switch",
        r#"{"providerId":"libretranslate"}"#,
    )
    .unwrap();
    let lines: Vec<&str> = response.split('\n').collect();
    assert_eq!(lines.len(), 3, "response was: {response}");
    assert!(
        lines[0].starts_with(r#"{"t":"http","id":3,"method":"GET""#),
        "line was: {}",
        lines[0]
    );
    assert!(
        lines[0].contains(r#""path":"/languages""#)
            && lines[0].contains(&format!(r#""host":"{host}""#)),
        "line was: {}",
        lines[0]
    );
    assert!(!lines[0].contains("x-parity"), "line was: {}", lines[0]);
    assert!(lines[1].contains(r#""path":"/frontend/settings""#));
    assert!(
        lines[2].starts_with(r#"{"t":"result","id":3,"result":{"languages":"#),
        "line was: {}",
        lines[2]
    );
    assert!(lines[2].contains(r#""error":null"#));
}

#[test]
fn google_requests_log_the_pre_rewrite_parity_host() {
    let mut session = Session::new().unwrap();
    ask(&mut session, CLOCK);
    fake(&mut session, GOOGLE_ROUTES);
    let updated = call(
        &mut session,
        1,
        "settings:update",
        r#"{"providers":{"google":{"authMode":"api-key","apiKey":"test-key"}}}"#,
    )
    .unwrap();
    assert!(
        updated.contains(r#""authMode":"api-key""#),
        "settings:update was: {updated}"
    );
    let switched = call(
        &mut session,
        2,
        "provider:switch",
        r#"{"providerId":"google"}"#,
    )
    .unwrap();
    let switch_lines: Vec<&str> = switched.split('\n').collect();
    assert_eq!(switch_lines.len(), 3, "switch was: {switched}");
    assert!(
        switch_lines[0]
            .starts_with(r#"{"t":"vault_read","id":2,"provider_id":"google","field":"apiKey"}"#),
        "line was: {}",
        switch_lines[0]
    );
    assert!(
        switch_lines[1].contains(r#""host":"translation.googleapis.com""#)
            && switch_lines[1].contains(r#""path":"/language/translate/v2/languages""#)
            && switch_lines[1].contains(r#""auth":true"#),
        "line was: {}",
        switch_lines[1]
    );
    let translated = call(
        &mut session,
        3,
        "translation:translate",
        r#"{"text":"Hi","source":{"mode":"auto"},"targetLanguage":"es"}"#,
    )
    .unwrap();
    let translate_lines: Vec<&str> = translated.split('\n').collect();
    assert_eq!(translate_lines.len(), 2, "response was: {translated}");
    assert!(
        translate_lines[0].contains(r#""host":"translation.googleapis.com""#)
            && translate_lines[0].contains(r#""method":"POST""#)
            && translate_lines[0].contains(r#""path":"/language/translate/v2""#)
            && translate_lines[0].contains(r#""body_form":["q=Hi","target=es","format=text"]"#),
        "line was: {}",
        translate_lines[0]
    );
    assert!(translate_lines[1].contains(r#""translatedText":"Hola""#));
}

const DETECT_ROUTES: &str = concat!(
    r#"[{"match":"GET /languages","status":200,"body":"#,
    r#"[{"code":"en","name":"English"}]},"#,
    r#"{"match":"GET /frontend/settings","status":200,"body":{}},"#,
    r#"{"match":"POST /detect","status":200,"body":[{"confidence":0.9,"language":"en"}]}]"#
);

#[test]
fn detect_and_language_list_write_http_and_result_lines() {
    let mut session = Session::new().unwrap();
    ask(&mut session, CLOCK);
    fake(&mut session, DETECT_ROUTES);
    let refused = call(
        &mut session,
        1,
        "translation:detect",
        r#"{"text":"Bonjour"}"#,
    )
    .unwrap();
    assert!(
        refused.contains(r#""category":"internal_app_error""#)
            && refused.contains(&format!(r#""message":"{NO_ADAPTER_DETECT}""#)),
        "response was: {refused}"
    );
    call(
        &mut session,
        2,
        "provider:switch",
        r#"{"providerId":"libretranslate"}"#,
    )
    .unwrap();
    let listed = call(
        &mut session,
        3,
        "language:list",
        r#"{"providerId":"libretranslate"}"#,
    )
    .unwrap();
    assert!(
        listed.starts_with(r#"{"t":"result","id":3,"result":["#),
        "response was: {listed}"
    );
    let cached = call(
        &mut session,
        4,
        "language:list",
        r#"{"providerId":"libretranslate"}"#,
    )
    .unwrap();
    assert_eq!(
        cached,
        r#"{"t":"result","id":4,"result":[{"code":"en","name":"English","providerCode":"en","supportsSource":true,"supportsTarget":true}]}"#
    );
    let detected = call(
        &mut session,
        5,
        "translation:detect",
        r#"{"text":"Bonjour"}"#,
    )
    .unwrap();
    let lines: Vec<&str> = detected.split('\n').collect();
    assert_eq!(lines.len(), 3, "response was: {detected}");
    assert!(
        lines[0].starts_with(
            r#"{"t":"vault_read","id":5,"provider_id":"libretranslate","field":"apiKey"}"#
        ),
        "line was: {}",
        lines[0]
    );
    assert!(
        lines[1].contains(r#""path":"/detect""#) && lines[1].contains(r#""method":"POST""#),
        "line was: {}",
        lines[1]
    );
    assert!(
        lines[2].contains(r#""detectedLanguage":"en""#) && lines[2].contains(r#""confidence":0.9"#),
        "line was: {}",
        lines[2]
    );
}

#[test]
fn a_foreign_request_in_the_fake_log_fails_the_next_drain() {
    let mut session = Session::new().unwrap();
    ask(&mut session, CLOCK);
    fake(&mut session, "[]");
    send_unattributed_request(&session);
    let response = call(&mut session, 7, "settings:get", "null").unwrap();
    assert_eq!(
        response,
        r#"{"t":"error","id":7,"category":"unknown","name":"Error","message":"oracle: unattributed http entry: GET /languages","app_text":"","detail":"oracle: unattributed http entry: GET /languages","rendered":"[unknown] Error: oracle: unattributed http entry: GET /languages"}"#
    );
}

fn send_unattributed_request(session: &Session) {
    let origin = session.fake_origin().expect("fake started");
    let host = origin.strip_prefix("http://").unwrap_or(&origin);
    let mut stream = TcpStream::connect(host).expect("fake reachable");
    write!(
        stream,
        "GET /languages HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n"
    )
    .expect("request sent");
    let mut response = String::new();
    stream.read_to_string(&mut response).expect("response read");
    assert!(response.starts_with("HTTP/1.1 404"), "was: {response}");
}
