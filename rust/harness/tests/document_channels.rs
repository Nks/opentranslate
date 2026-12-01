use opentranslate_harness::Session;

const CLOCK: &str = r#"{"t":"clock","ms":1700000000000}"#;
const NO_ADAPTER_STATUS: &str = r#"{"t":"result","id":1,"result":{"supported":false,"formats":[],"message":"No provider selected"}}"#;
const INVALID_DROP: &str = "document:drop: invalid request payload";
const INVALID_TRANSLATE: &str = "document:translate: invalid request payload";
const NUL_PATH_PAYLOAD: &str = concat!(r#"{"filePath":"/a"#, "\\u0000", r#"b.txt"}"#);

fn ask(session: &mut Session, line: &str) -> Option<String> {
    session.handle_line(line)
}

fn call(session: &mut Session, id: i64, channel: &str, args: &str) -> Option<String> {
    ask(
        session,
        &format!(r#"{{"t":"call","id":{id},"channel":"{channel}","args":{args}}}"#),
    )
}

fn app_error(id: i64, message: &str) -> String {
    let head = format!(
        r#"{{"t":"error","id":{id},"category":"internal_app_error","name":"AppError","message":"{message}""#
    );
    let tail = format!(
        r#","app_text":"{message}","detail":null,"rendered":"[internal_app_error] AppError: {message}"}}"#
    );
    head + &tail
}

#[test]
fn status_without_an_adapter_answers_the_no_provider_capability() {
    let mut session = Session::new().unwrap();
    ask(&mut session, CLOCK);
    assert_eq!(
        call(&mut session, 1, "document:status", "null").as_deref(),
        Some(NO_ADAPTER_STATUS)
    );
}

#[test]
fn pick_answers_null_for_a_cancelled_dialog_and_for_an_empty_queue() {
    let mut session = Session::new().unwrap();
    ask(&mut session, CLOCK);
    ask(&mut session, r#"{"t":"dialog","cancel":true}"#);
    assert_eq!(
        call(&mut session, 2, "document:pick", "null").as_deref(),
        Some(r#"{"t":"result","id":2,"result":null}"#)
    );
    assert_eq!(
        call(&mut session, 3, "document:pick", "null").as_deref(),
        Some(r#"{"t":"result","id":3,"result":null}"#)
    );
}

#[test]
fn pick_consumes_the_queued_dialog_even_when_the_select_fails() {
    let mut session = Session::new().unwrap();
    ask(&mut session, CLOCK);
    ask(&mut session, r#"{"t":"dialog","path":"/tmp/notes.txt"}"#);
    let refused = call(&mut session, 1, "document:pick", "null").unwrap();
    assert_eq!(refused, app_error(1, "no active provider adapter"));
    assert_eq!(
        call(&mut session, 2, "document:pick", "null").as_deref(),
        Some(r#"{"t":"result","id":2,"result":null}"#),
        "the failed pick must have consumed the queued dialog"
    );
}

#[test]
fn drop_refuses_payloads_outside_the_single_file_path_shape() {
    let mut session = Session::new().unwrap();
    ask(&mut session, CLOCK);
    let payloads: [&str; 5] = [
        "null",
        "{}",
        r#"{"filePath":5}"#,
        r#"{"filePath":"a.txt","extra":1}"#,
        r#"["a.txt"]"#,
    ];
    for (index, payload) in payloads.iter().enumerate() {
        let id = i64::try_from(index + 1).unwrap_or_default();
        assert_eq!(
            call(&mut session, id, "document:drop", payload).as_deref(),
            Some(&app_error(id, INVALID_DROP)[..]),
            "payload was: {payload}"
        );
    }
}

#[test]
fn drop_hands_the_core_the_file_path_string_rules() {
    let mut session = Session::new().unwrap();
    ask(&mut session, CLOCK);
    let long_path = format!(r#"{{"filePath":"/a/{}"}}"#, "b".repeat(4096));
    let payloads: [&str; 3] = [r#"{"filePath":""}"#, NUL_PATH_PAYLOAD, &long_path];
    for (index, payload) in payloads.iter().enumerate() {
        let id = i64::try_from(index + 10).unwrap_or_default();
        assert_eq!(
            call(&mut session, id, "document:drop", payload).as_deref(),
            Some(&app_error(id, INVALID_DROP)[..]),
            "payload was: {payload}"
        );
    }
}

#[test]
fn translate_refuses_payloads_outside_the_request_schema() {
    let mut session = Session::new().unwrap();
    ask(&mut session, CLOCK);
    let payloads: [&str; 9] = [
        "null",
        "{}",
        r#"["/a.txt",{"mode":"auto"},"ru"]"#,
        r#"{"filePath":"/a.txt"}"#,
        r#"{"filePath":"/a.txt","sourceLanguage":{"mode":"auto"},"targetLanguage":"ru","outputPath":"/tmp/stolen"}"#,
        r#"{"filePath":5,"sourceLanguage":{"mode":"auto"},"targetLanguage":"ru"}"#,
        r#"{"filePath":"/a.txt","sourceLanguage":{"mode":"nope"},"targetLanguage":"ru"}"#,
        r#"{"filePath":"/a.txt","sourceLanguage":{"mode":"auto","code":"en"},"targetLanguage":"ru"}"#,
        r#"{"filePath":"/a.txt","sourceLanguage":{"mode":"explicit"},"targetLanguage":"ru"}"#,
    ];
    for (index, payload) in payloads.iter().enumerate() {
        let id = i64::try_from(index + 1).unwrap_or_default();
        assert_eq!(
            call(&mut session, id, "document:translate", payload).as_deref(),
            Some(&app_error(id, INVALID_TRANSLATE)[..]),
            "payload was: {payload}"
        );
    }
}

#[test]
fn translate_hands_the_core_the_string_rules() {
    let mut session = Session::new().unwrap();
    ask(&mut session, CLOCK);
    let payloads: [&str; 3] = [
        r#"{"filePath":"/a.txt","sourceLanguage":{"mode":"auto"},"targetLanguage":"../../ru"}"#,
        r#"{"filePath":"/a.txt","sourceLanguage":{"mode":"explicit","code":"en-"},"targetLanguage":"ru"}"#,
        r#"{"filePath":"","sourceLanguage":{"mode":"auto"},"targetLanguage":"ru"}"#,
    ];
    for (index, payload) in payloads.iter().enumerate() {
        let id = i64::try_from(index + 1).unwrap_or_default();
        assert_eq!(
            call(&mut session, id, "document:translate", payload).as_deref(),
            Some(&app_error(id, INVALID_TRANSLATE)[..]),
            "payload was: {payload}"
        );
    }
}

#[test]
fn reveal_without_a_previous_output_errors_and_writes_no_reveal_line() {
    let mut session = Session::new().unwrap();
    ask(&mut session, CLOCK);
    let response = call(&mut session, 1, "document:reveal", "null").unwrap();
    assert_eq!(
        response,
        app_error(1, "document:reveal: no translated file to show yet")
    );
    assert!(!response.contains("\"t\":\"reveal\""));
    assert_eq!(session.take_loose_lines(), Vec::<String>::new());
}
