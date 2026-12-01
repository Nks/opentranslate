use opentranslate_harness::Session;

const INVALID_WITH_NULL_ID: &str = concat!(
    r#"{"t":"error","id":null,"category":"unknown","name":"Error","#,
    r#""message":"oracle: invalid request line","app_text":"oracle: invalid request line","#,
    r#""detail":null,"rendered":"[unknown] Error: oracle: invalid request line"}"#
);

fn invalid(id: &str) -> String {
    INVALID_WITH_NULL_ID.replace(r#""id":null"#, &format!(r#""id":{id}"#))
}

fn ask(session: &mut Session, line: &str) -> Vec<String> {
    let mut transcript: Vec<String> = Vec::new();
    if let Some(response) = session.handle_line(line) {
        transcript.extend(response.split('\n').map(str::to_owned));
    }
    transcript.extend(session.take_loose_lines());
    transcript
}

#[test]
fn shortcut_requires_accelerator_and_enabled() {
    let mut session = Session::new().unwrap();
    let cases: [(&str, &str); 4] = [
        (
            r#"{"t":"shortcut","id":1,"enabled":true,"platform":"darwin"}"#,
            "1",
        ),
        (
            r#"{"t":"shortcut","id":2,"accelerator":"Cmd+C+C","platform":"darwin"}"#,
            "2",
        ),
        (
            r#"{"t":"shortcut","id":3,"accelerator":null,"enabled":true}"#,
            "3",
        ),
        (
            r#"{"t":"shortcut","id":4,"accelerator":"Cmd+C+C","enabled":"true","platform":"darwin"}"#,
            "4",
        ),
    ];
    for (line, id) in cases {
        assert_eq!(ask(&mut session, line), vec![invalid(id)], "line: {line}");
    }
}

#[test]
fn shortcut_platform_must_equal_the_default_linux_case_platform() {
    let mut session = Session::new().unwrap();
    let cases: [(&str, &str); 4] = [
        (
            r#"{"t":"shortcut","id":5,"accelerator":"Cmd+C+C","enabled":true,"platform":"win95"}"#,
            "5",
        ),
        (
            r#"{"t":"shortcut","id":6,"accelerator":"Cmd+C+C","enabled":true,"platform":null}"#,
            "6",
        ),
        (
            r#"{"t":"shortcut","id":7,"accelerator":"Cmd+C+C","enabled":true,"platform":"win32"}"#,
            "7",
        ),
        (
            r#"{"t":"shortcut","id":8,"accelerator":"Cmd+C+C","enabled":true,"platform":"darwin"}"#,
            "8",
        ),
    ];
    for (line, id) in cases {
        assert_eq!(ask(&mut session, line), vec![invalid(id)], "line: {line}");
    }
    assert_eq!(
        ask(
            &mut session,
            r#"{"t":"shortcut","accelerator":"Cmd+C+C","enabled":true,"platform":"linux"}"#
        ),
        Vec::<String>::new()
    );
}

#[test]
fn clipboard_line_accepts_text_or_failing_read_but_not_both() {
    let mut session = Session::new().unwrap();
    assert_eq!(
        ask(
            &mut session,
            r#"{"t":"clipboard","id":5,"text":"Hola","fail":true}"#
        ),
        vec![invalid("5")]
    );
    assert_eq!(
        ask(&mut session, r#"{"t":"clipboard","id":6,"fail":false}"#),
        vec![invalid("6")]
    );
    assert_eq!(
        ask(&mut session, r#"{"t":"clipboard","id":7,"text":null}"#),
        vec![invalid("7")]
    );
    assert_eq!(
        ask(&mut session, r#"{"t":"clipboard","id":8}"#),
        vec![invalid("8")]
    );
    assert_eq!(
        ask(&mut session, r#"{"t":"clipboard","fail":true}"#),
        Vec::<String>::new()
    );
    assert_eq!(
        ask(&mut session, r#"{"t":"clipboard","text":"Hola"}"#),
        Vec::<String>::new()
    );
}

#[test]
fn key_line_requires_a_string_key_and_boolean_flags() {
    let mut session = Session::new().unwrap();
    let cases: [(&str, &str); 4] = [
        (r#"{"t":"key","id":11}"#, "11"),
        (r#"{"t":"key","id":12,"key":5}"#, "12"),
        (r#"{"t":"key","id":13,"key":"C","meta":"true"}"#, "13"),
        (r#"{"t":"key","id":14,"key":"C","shift":null}"#, "14"),
    ];
    for (line, id) in cases {
        assert_eq!(ask(&mut session, line), vec![invalid(id)], "line: {line}");
    }
    assert_eq!(
        ask(
            &mut session,
            r#"{"t":"key","id":15,"key":"C","meta":true,"ctrl":false,"alt":true,"shift":false}"#
        ),
        Vec::<String>::new()
    );
    assert_eq!(
        ask(&mut session, r#"{"t":"key","key":"C","meta":true}"#),
        Vec::<String>::new()
    );
}

#[test]
fn settle_never_echoes_the_request_id() {
    let mut session = Session::new().unwrap();
    assert_eq!(
        ask(&mut session, r#"{"t":"settle","id":9}"#),
        vec![r#"{"t":"settled","events":0}"#.to_owned()]
    );
}

#[test]
fn shortcut_without_platform_is_valid() {
    let mut session = Session::new().unwrap();
    assert_eq!(
        ask(
            &mut session,
            r#"{"t":"shortcut","accelerator":"Cmd+C+C","enabled":false}"#
        ),
        Vec::<String>::new()
    );
}

#[test]
fn a_rejected_accelerator_answers_the_parse_reason() {
    let mut session = Session::new().unwrap();
    let lines = ask(
        &mut session,
        r#"{"t":"shortcut","id":1,"accelerator":"definitely-not-a-shortcut","enabled":true,"platform":"linux"}"#,
    );
    assert_eq!(lines.len(), 1);
    assert!(
        lines[0].contains(r#""message":"Shortcut must include at least one modifier and one key""#),
        "line: {}",
        lines[0]
    );
    assert!(lines[0].contains(r#""id":1"#), "line: {}", lines[0]);
}
