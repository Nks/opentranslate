use opentranslate_harness::Session;

const CLOCK: &str = r#"{"t":"clock","ms":1700000000000}"#;
const UUID: &str = "5f7f0d2a-0000-4000-8000-0000000000c3";
const DOCUMENT_ROUTES: &str = r#"[{"match":"GET /languages","status":200,"body":[{"code":"en","name":"English"}]},{"match":"GET /frontend/settings","status":200,"body":{"filesTranslation":true,"supportedFilesFormat":[".txt"]}},{"match":"POST /translate_file","status":200,"body":{"translatedFileUrl":"<fake>/download_file/unit-1"}},{"match":"GET /download_file/unit-1","status":200,"raw":true,"body":"RevealBytes"}]"#;
const AVAILABLE_STATUS: &str = r#"{"t":"result","id":2,"result":{"supported":true,"formats":[".txt"],"message":"Document translation available"}}"#;
const TRANSLATE_PICKED_ERROR: &str =
    r#"{"filePath":"/elsewhere/notes.txt","sourceLanguage":{"mode":"auto"},"targetLanguage":"de"}"#;
const FLOW_DUMP: &str = r#"{"t":"dump","id":5,"documents":[{"path":"docs/notes.ru.translated.txt","kind":"file","size":11,"sha256":"49ca0b8d40ec07bc8790b131896ebce95e7dd95ca7ec40c1164797754b4adb65"},{"path":"docs/notes.txt","kind":"file","size":5,"sha256":"185f8db32271fe25f561a6fc938b2e264306ec304eda518007d1764826381969"}]}"#;

fn ask(session: &mut Session, line: &str) -> Option<String> {
    session.handle_line(line)
}

fn call(session: &mut Session, id: i64, channel: &str, args: &str) -> Option<String> {
    ask(
        session,
        &format!(r#"{{"t":"call","id":{id},"channel":"{channel}","args":{args}}}"#),
    )
}

fn drop_args(root: &str) -> String {
    format!(r#"{{"filePath":"{root}/docs/notes.txt"}}"#)
}

fn translate_args(root: &str) -> String {
    format!(
        r#"{{"filePath":"{root}/docs/notes.txt","sourceLanguage":{{"mode":"auto"}},"targetLanguage":"ru"}}"#
    )
}

fn start_documents_flow(session: &mut Session) -> String {
    ask(session, CLOCK);
    let started = ask(
        session,
        &format!(r#"{{"t":"fake","routes":{DOCUMENT_ROUTES}}}"#),
    );
    assert_eq!(started, None, "the fake line must answer nothing");
    ask(
        session,
        r#"{"t":"file","path":"docs/notes.txt","text":"Hello"}"#,
    );
    ask(session, &format!(r#"{{"t":"uuid","value":"{UUID}"}}"#));
    let switched = call(
        session,
        1,
        "provider:switch",
        r#"{"providerId":"libretranslate"}"#,
    );
    assert!(switched.is_some(), "provider:switch must answer");
    session.data_root().to_string_lossy().into_owned()
}

#[test]
fn drop_translate_and_reveal_answer_the_oracle_lines() {
    let mut session = Session::new().unwrap();
    let root = start_documents_flow(&mut session);
    let dropped = call(&mut session, 2, "document:drop", &drop_args(&root)).unwrap();
    let drop_lines: Vec<&str> = dropped.split('\n').collect();
    assert!(
        drop_lines
            .iter()
            .any(|line| line.contains(r#""path":"/frontend/settings""#)),
        "response was: {dropped}"
    );
    assert_eq!(
        *drop_lines.last().unwrap(),
        format!(
            r#"{{"t":"result","id":2,"result":{{"filePath":"{root}/docs/notes.txt","fileName":"notes.txt","extension":".txt"}}}}"#
        )
    );
    let translated = call(
        &mut session,
        3,
        "document:translate",
        &translate_args(&root),
    )
    .unwrap();
    let translate_lines: Vec<&str> = translated.split('\n').collect();
    assert!(
        translate_lines
            .iter()
            .any(|line| line.contains(r#""path":"/translate_file""#)),
        "response was: {translated}"
    );
    assert!(
        translate_lines
            .iter()
            .any(|line| line.contains(r#""path":"/download_file/unit-1""#)),
        "response was: {translated}"
    );
    assert_eq!(
        *translate_lines.last().unwrap(),
        format!(
            r#"{{"t":"result","id":3,"result":{{"outputPath":"{root}/docs/notes.ru.translated.txt","provider":"libretranslate"}}}}"#
        )
    );
    let revealed = call(&mut session, 4, "document:reveal", "null").unwrap();
    let reveal_lines: Vec<&str> = revealed.split('\n').collect();
    assert_eq!(reveal_lines.len(), 2, "response was: {revealed}");
    assert_eq!(
        reveal_lines[0],
        format!(r#"{{"t":"reveal","id":4,"path":"{root}/docs/notes.ru.translated.txt"}}"#)
    );
    assert_eq!(reveal_lines[1], r#"{"t":"result","id":4,"result":null}"#);
    let dumped = ask(&mut session, r#"{"t":"dump","id":5,"what":"documents"}"#).unwrap();
    assert_eq!(dumped, FLOW_DUMP);
    assert!(!dumped.contains(".partial"));
}

#[test]
fn the_last_output_survives_a_later_failed_translate_and_reveals_twice() {
    let mut session = Session::new().unwrap();
    let root = start_documents_flow(&mut session);
    call(&mut session, 2, "document:drop", &drop_args(&root)).unwrap();
    call(
        &mut session,
        3,
        "document:translate",
        &translate_args(&root),
    )
    .unwrap();
    let not_selected = call(
        &mut session,
        4,
        "document:translate",
        TRANSLATE_PICKED_ERROR,
    )
    .unwrap();
    assert!(
        not_selected
            .contains("document:translate: file was not selected through the document picker"),
        "response was: {not_selected}"
    );
    for id in [5, 6] {
        let response = call(&mut session, id, "document:reveal", "null").unwrap();
        let lines: Vec<&str> = response.split('\n').collect();
        assert_eq!(lines.len(), 2, "response was: {response}");
        assert_eq!(
            lines[0],
            format!(r#"{{"t":"reveal","id":{id},"path":"{root}/docs/notes.ru.translated.txt"}}"#)
        );
        assert_eq!(
            lines[1],
            format!(r#"{{"t":"result","id":{id},"result":null}}"#)
        );
    }
}

#[test]
fn status_with_a_document_capable_provider_reports_formats_and_http_lines() {
    let mut session = Session::new().unwrap();
    start_documents_flow(&mut session);
    let response = call(&mut session, 2, "document:status", "null").unwrap();
    let lines: Vec<&str> = response.split('\n').collect();
    assert!(
        lines.iter().any(
            |line| line.starts_with(r#"{"t":"http","id":2,"method":"GET""#)
                && line.contains(r#""path":"/frontend/settings""#)
        ),
        "response was: {response}"
    );
    assert_eq!(*lines.last().unwrap(), AVAILABLE_STATUS);
}
