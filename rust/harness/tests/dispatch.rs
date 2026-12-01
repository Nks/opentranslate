use opentranslate_harness::Session;

const INVALID_WITH_NULL_ID: &str = concat!(
    r#"{"t":"error","id":null,"category":"unknown","name":"Error","#,
    r#""message":"oracle: invalid request line","app_text":"oracle: invalid request line","#,
    r#""detail":null,"rendered":"[unknown] Error: oracle: invalid request line"}"#
);

fn invalid(id: &str) -> String {
    INVALID_WITH_NULL_ID.replace(r#""id":null"#, &format!(r#""id":{id}"#))
}

fn not_wired(id: &str) -> String {
    INVALID_WITH_NULL_ID
        .replace("oracle: invalid request line", "oracle: not wired yet")
        .replace(r#""id":null"#, &format!(r#""id":{id}"#))
}

fn vault_after_boot(id: &str) -> String {
    INVALID_WITH_NULL_ID
        .replace(
            "oracle: invalid request line",
            "oracle: vault_encrypt_available after boot",
        )
        .replace(r#""id":null"#, &format!(r#""id":{id}"#))
}

fn ask(session: &mut Session, line: &str) -> Option<String> {
    session.handle_line(line)
}

fn settings_get(session: &mut Session, id: i64) -> Option<String> {
    ask(
        session,
        &format!(r#"{{"t":"call","id":{id},"channel":"settings:get","args":null}}"#),
    )
}

#[test]
fn malformed_json_answers_invalid_with_null_id() {
    let mut session = Session::new().unwrap();
    assert_eq!(
        ask(&mut session, "not json"),
        Some(INVALID_WITH_NULL_ID.to_owned())
    );
    assert_eq!(
        ask(&mut session, "[1,2]"),
        Some(INVALID_WITH_NULL_ID.to_owned())
    );
    assert_eq!(ask(&mut session, ""), Some(INVALID_WITH_NULL_ID.to_owned()));
}

#[test]
fn line_without_type_answers_invalid() {
    let mut session = Session::new().unwrap();
    assert_eq!(ask(&mut session, r#"{"id":7}"#), Some(invalid("7")));
    assert_eq!(ask(&mut session, r#"{"t":42,"id":8}"#), Some(invalid("8")));
}

#[test]
fn unknown_line_types_answer_not_wired() {
    let mut session = Session::new().unwrap();
    let cases: [(&str, &str); 3] = [
        (r#"{"t":"chord_capability","id":9}"#, "9"),
        (
            r#"{"t":"close_response","id":10,"choice":"hide","remember":true}"#,
            "10",
        ),
        (
            r#"{"t":"endpoint_override","id":11,"google":"http://127.0.0.1:1"}"#,
            "11",
        ),
    ];
    for (line, id) in cases {
        assert_eq!(ask(&mut session, line), Some(not_wired(id)));
    }
}

#[test]
fn fake_line_without_a_routes_array_is_rejected_before_any_spawn() {
    let mut session = Session::new().unwrap();
    let response = ask(&mut session, r#"{"t":"fake","id":12,"routes":5}"#).unwrap();
    assert!(
        response.contains(r#""message":"oracle: fake routes rejected""#)
            && response.contains(r#""app_text":""#)
            && response.contains("\"detail\":\""),
        "response was: {response}"
    );
    assert_eq!(
        ask(
            &mut session,
            r#"{"t":"vault_encrypt_available","value":false}"#
        ),
        None,
        "a rejected fake line must not boot"
    );
}

#[test]
fn setup_lines_answer_nothing() {
    let mut session = Session::new().unwrap();
    assert_eq!(
        ask(&mut session, r#"{"t":"clock","ms":1700000000000}"#),
        None
    );
    assert_eq!(
        ask(
            &mut session,
            r#"{"t":"uuid","value":"5f7f0d2a-0000-4000-8000-00000000000a"}"#
        ),
        None
    );
    assert_eq!(
        ask(&mut session, r#"{"t":"dialog","path":"/tmp/x.json"}"#),
        None
    );
    assert_eq!(ask(&mut session, r#"{"t":"dialog","cancel":true}"#), None);
    assert_eq!(
        ask(
            &mut session,
            r#"{"t":"vault_encrypt_available","value":false}"#
        ),
        None
    );
}

#[test]
fn setup_lines_reject_bad_values() {
    let mut session = Session::new().unwrap();
    assert_eq!(
        ask(&mut session, r#"{"t":"clock","ms":"x","id":2}"#),
        Some(invalid("2"))
    );
    assert_eq!(
        ask(&mut session, r#"{"t":"clock","id":3}"#),
        Some(invalid("3"))
    );
    assert_eq!(
        ask(&mut session, r#"{"t":"uuid","value":42,"id":4}"#),
        Some(invalid("4"))
    );
    assert_eq!(
        ask(&mut session, r#"{"t":"dialog","cancel":false,"id":5}"#),
        Some(invalid("5"))
    );
    assert_eq!(
        ask(&mut session, r#"{"t":"dialog","id":6}"#),
        Some(invalid("6"))
    );
    assert_eq!(
        ask(
            &mut session,
            r#"{"t":"vault_encrypt_available","value":"yes","id":7}"#
        ),
        Some(invalid("7"))
    );
}

#[test]
fn vault_available_after_boot_answers_after_boot() {
    let mut session = Session::new().unwrap();
    settings_get(&mut session, 1).unwrap();
    assert_eq!(
        ask(
            &mut session,
            r#"{"t":"vault_encrypt_available","value":true,"id":8}"#
        ),
        Some(vault_after_boot("8"))
    );
    assert_eq!(
        ask(&mut session, r#"{"t":"vault_encrypt_available","id":9}"#),
        Some(vault_after_boot("9"))
    );
}

#[test]
fn non_wired_call_does_not_boot() {
    let mut session = Session::new().unwrap();
    assert_eq!(
        ask(
            &mut session,
            r#"{"t":"call","id":1,"channel":"window:close-response","args":null}"#
        ),
        Some(not_wired("1"))
    );
    assert_eq!(
        ask(
            &mut session,
            r#"{"t":"vault_encrypt_available","value":false}"#
        ),
        None
    );
}

#[test]
fn oracle_wired_channel_outside_this_slice_boots_but_answers_not_wired() {
    let mut session = Session::new().unwrap();
    assert_eq!(
        ask(
            &mut session,
            r#"{"t":"call","id":1,"channel":"app:get-version","args":null}"#
        ),
        Some(not_wired("1"))
    );
    assert_eq!(
        ask(
            &mut session,
            r#"{"t":"vault_encrypt_available","value":true}"#
        ),
        Some(vault_after_boot("null"))
    );
}

#[test]
fn call_without_channel_answers_not_wired() {
    let mut session = Session::new().unwrap();
    assert_eq!(
        ask(&mut session, r#"{"t":"call","id":4}"#),
        Some(not_wired("4"))
    );
}

#[test]
fn start_wait_and_duplicates() {
    let mut session = Session::new().unwrap();
    assert_eq!(
        ask(&mut session, r#"{"t":"wait","id":5}"#),
        Some(invalid("5"))
    );
    assert_eq!(
        ask(&mut session, r#"{"t":"start","channel":"settings:get"}"#),
        Some(invalid("null"))
    );
    ask(&mut session, CLOCK_LINE);
    assert_eq!(
        ask(
            &mut session,
            r#"{"t":"start","id":1,"channel":"settings:get","args":null}"#
        ),
        None
    );
    assert_eq!(
        ask(
            &mut session,
            r#"{"t":"start","id":1,"channel":"settings:get","args":null}"#
        ),
        Some(invalid("1"))
    );
    let drained = ask(&mut session, r#"{"t":"wait","id":1}"#).unwrap();
    assert!(drained.starts_with(r#"{"t":"result","id":1,"result":{"app":"#));
    assert!(!drained.contains('\n'));
    assert_eq!(
        ask(&mut session, r#"{"t":"wait","id":1}"#),
        Some(invalid("1"))
    );
    assert_eq!(ask(&mut session, r#"{"t":"wait"}"#), Some(invalid("null")));
}

const CLOCK_LINE: &str = r#"{"t":"clock","ms":1700000000000}"#;

#[test]
fn start_of_oracle_wired_unsliced_channel_defers_not_wired_to_wait() {
    let mut session = Session::new().unwrap();
    assert_eq!(
        ask(
            &mut session,
            r#"{"t":"start","id":2,"channel":"app:get-platform","args":null}"#
        ),
        None
    );
    assert_eq!(
        ask(&mut session, r#"{"t":"wait","id":2}"#),
        Some(not_wired("2"))
    );
}

#[test]
fn start_of_unknown_channel_defers_not_wired_to_wait_and_does_not_boot() {
    let mut session = Session::new().unwrap();
    assert_eq!(
        ask(
            &mut session,
            r#"{"t":"start","id":3,"channel":"window:close-response","args":null}"#
        ),
        None
    );
    assert_eq!(
        ask(&mut session, r#"{"t":"wait","id":3}"#),
        Some(not_wired("3"))
    );
    assert_eq!(
        ask(
            &mut session,
            r#"{"t":"vault_encrypt_available","value":true}"#
        ),
        None
    );
}
