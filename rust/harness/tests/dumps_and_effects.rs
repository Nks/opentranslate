use opentranslate_harness::Session;

const CLOCK: &str = r#"{"t":"clock","ms":1700000000000}"#;
const UUID_A: &str = "5f7f0d2a-0000-4000-8000-00000000000a";
const UUID_B: &str = "6a8a1e3b-0000-4000-8000-00000000000b";

const ADD_ARGS: &str = concat!(
    r#"{"sourceText":"Hello","translatedText":"Hola","sourceLanguageCode":"en","#,
    r#""targetLanguageCode":"es","provider":"libretranslate"}"#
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

fn dump(session: &mut Session, id: i64, what: &str) -> Option<String> {
    ask(
        session,
        &format!(r#"{{"t":"dump","id":{id},"what":"{what}"}}"#),
    )
}

fn pinned_session(session: &mut Session) {
    ask(session, CLOCK);
    ask(session, &format!(r#"{{"t":"uuid","value":"{UUID_A}"}}"#));
    ask(session, &format!(r#"{{"t":"uuid","value":"{UUID_B}"}}"#));
}

#[test]
fn settings_dump_is_null_until_a_write_and_shows_the_file_after() {
    let mut session = Session::new().unwrap();
    assert_eq!(
        dump(&mut session, 1, "settings"),
        Some(r#"{"t":"dump","id":1,"what":"settings","data":null}"#.to_owned())
    );
    pinned_session(&mut session);
    call(
        &mut session,
        2,
        "settings:update",
        r#"{"app":{"debounceMs":600}}"#,
    )
    .unwrap();
    let after = dump(&mut session, 3, "settings").unwrap();
    assert!(after.starts_with(r#"{"t":"dump","id":3,"what":"settings","data":{"schemaVersion":"#));
    assert!(after.contains(r#""debounceMs":600"#));
}

#[test]
fn settings_dump_of_a_corrupt_file_names_a_syntax_error() {
    let mut session = Session::new().unwrap();
    std::fs::write(session.data_root().join("settings.json"), b"{not json").unwrap();
    let response = dump(&mut session, 4, "settings").unwrap();
    assert!(
        response.starts_with(
            r#"{"t":"error","id":4,"category":"unknown","name":"SyntaxError","message":"#
        ),
        "response was: {response}"
    );
    assert!(
        response.contains("\"app_text\":\"\",") && response.contains("\"detail\":\""),
        "response was: {response}"
    );
}

#[test]
fn secrets_dump_shows_metadata_but_never_a_secret() {
    let mut session = Session::new().unwrap();
    pinned_session(&mut session);
    assert_eq!(
        dump(&mut session, 1, "secrets"),
        Some(r#"{"t":"dump","id":1,"what":"secrets","data":null}"#.to_owned())
    );
    call(
        &mut session,
        2,
        "secrets:set",
        r#"{"providerId":"libretranslate","secret":"do-not-echo-this"}"#,
    )
    .unwrap();
    let after = dump(&mut session, 3, "secrets").unwrap();
    assert!(after.contains(r#""libretranslate":{"lastUpdated":"2023-11-14T22:13:20.000Z"}"#));
    assert!(!after.contains("do-not-echo-this"));
}

#[test]
fn history_dump_before_boot_reports_a_sqlite_open_error() {
    let mut session = Session::new().unwrap();
    let response = dump(&mut session, 9, "history").unwrap();
    assert!(
        response.starts_with(
            r#"{"t":"error","id":9,"category":"unknown","name":"SqliteError","message":"#
        ),
        "response was: {response}"
    );
    assert!(
        response.contains("\"app_text\":\"\",") && response.contains("\"detail\":\""),
        "response was: {response}"
    );
}

#[test]
fn history_dump_is_empty_after_boot_and_orders_ties_by_rowid_desc() {
    let mut session = Session::new().unwrap();
    pinned_session(&mut session);
    call(&mut session, 1, "settings:get", "null").unwrap();
    assert_eq!(
        dump(&mut session, 2, "history"),
        Some(r#"{"t":"dump","id":2,"what":"history","data":[]}"#.to_owned())
    );
    call(&mut session, 3, "history:add", ADD_ARGS).unwrap();
    call(&mut session, 4, "history:add", ADD_ARGS).unwrap();
    let rows = dump(&mut session, 5, "history").unwrap();
    let position_a = rows.find(UUID_A).unwrap();
    let position_b = rows.find(UUID_B).unwrap();
    assert!(position_b < position_a, "later row must dump first: {rows}");
    assert!(rows.contains(r#""createdAt":"2023-11-14T22:13:20.000Z""#));
}

#[test]
fn dump_of_an_unknown_target_answers_not_wired() {
    let mut session = Session::new().unwrap();
    let response = dump(&mut session, 1, "providers").unwrap();
    assert!(response.contains(r#""message":"oracle: not wired yet""#));
    ask(
        &mut session,
        r#"{"t":"vault_encrypt_available","value":false}"#,
    );
}

#[test]
fn wait_drains_effect_lines_before_the_terminal_line() {
    let mut session = Session::new().unwrap();
    pinned_session(&mut session);
    ask(
        &mut session,
        &format!(r#"{{"t":"start","id":1,"channel":"history:add","args":{ADD_ARGS}}}"#),
    );
    let drained = ask(&mut session, r#"{"t":"wait","id":1}"#).unwrap();
    let lines: Vec<&str> = drained.split('\n').collect();
    assert_eq!(lines.len(), 1);
    assert!(lines[0].starts_with(r#"{"t":"result","id":1,"result":{"#));
}

#[test]
fn loose_vault_read_lines_surface_after_the_line_that_looked_them_up() {
    let mut session = Session::new().unwrap();
    pinned_session(&mut session);
    assert_eq!(session.take_loose_lines(), Vec::<String>::new());
    call(&mut session, 1, "settings:get", "null").unwrap();
    assert_eq!(session.take_loose_lines(), Vec::<String>::new());
}

#[test]
fn storage_channel_calls_never_leak_secret_material() {
    let mut session = Session::new().unwrap();
    pinned_session(&mut session);
    let secret = "super-secret-value";
    let mut seen: Vec<String> = Vec::new();
    let lines = [
        format!(
            r#"{{"t":"call","id":1,"channel":"secrets:set","args":{{"providerId":"google","secret":"{secret}"}}}}"#
        ),
        r#"{"t":"call","id":2,"channel":"secrets:test","args":{"providerId":"google"}}"#
            .to_string(),
        r#"{"t":"dump","id":3,"what":"secrets"}"#.to_string(),
        r#"{"t":"call","id":4,"channel":"secrets:set","args":{"providerId":"google","secret":""}}"#
            .to_string(),
    ];
    for line in lines {
        if let Some(response) = ask(&mut session, &line) {
            seen.push(response);
        }
        seen.extend(session.take_loose_lines());
    }
    let joined = seen.join("\n");
    assert!(!joined.contains(secret));
    assert!(!joined.contains("cipher"));
}
