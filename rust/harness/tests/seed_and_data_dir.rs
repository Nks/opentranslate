use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use opentranslate_harness::Session;
use serde_json::{Value, json};

const SEED_AFTER_BOOT: &str = concat!(
    r#"{"t":"error","id":null,"category":"unknown","name":"Error","#,
    r#""message":"oracle: seed after boot","app_text":"oracle: seed after boot","#,
    r#""detail":null,"rendered":"[unknown] Error: oracle: seed after boot"}"#
);

const INVALID: &str = concat!(
    r#"{"t":"error","id":null,"category":"unknown","name":"Error","#,
    r#""message":"oracle: invalid request line","app_text":"oracle: invalid request line","#,
    r#""detail":null,"rendered":"[unknown] Error: oracle: invalid request line"}"#
);

const SETTINGS_SEED: &str = r#"{"app":{"debounceMs":700},"extra":"kept-verbatim"}"#;
const SECRETS_SEED: &str = r#"{"google":{"lastUpdated":"2023-11-14T22:13:20.000Z"}}"#;
const CORRUPT_SETTINGS_SEED: &str = r#"{"app": broken"#;
const CORRUPT_SECRETS_SEED: &str = "{x";

const DUMP_SETTINGS: &str = r#"{"t":"dump","id":1,"what":"settings"}"#;
const DUMP_SECRETS: &str = r#"{"t":"dump","id":1,"what":"secrets"}"#;

const SETTINGS_RESULT: &str = r#"{"t":"result","id":1,"result":{"app":"#;

fn with_id(line: &str, id: i64) -> String {
    line.replace(r#""id":null"#, &format!(r#""id":{id}"#))
}

fn ask(session: &mut Session, line: &str) -> Option<String> {
    session.handle_line(line)
}

fn seed_line(name: &str, text: &str) -> String {
    json!({"t": "seed", "name": name, "text": text}).to_string()
}

fn seed_line_with_id(id: i64, name: &Value, text: &Value) -> String {
    json!({"t": "seed", "id": id, "name": name, "text": text}).to_string()
}

fn dump_line(what: &str, data: &str) -> String {
    format!(r#"{{"t":"dump","id":1,"what":"{what}","data":{data}}}"#)
}

fn read_data_file(session: &Session, name: &str) -> String {
    std::fs::read_to_string(session.data_root().join(name)).unwrap()
}

#[test]
fn seed_writes_settings_verbatim_before_boot() {
    let mut session = Session::new().unwrap();
    assert_eq!(
        ask(&mut session, &seed_line("settings.json", SETTINGS_SEED)),
        None
    );
    assert_eq!(read_data_file(&session, "settings.json"), SETTINGS_SEED);
    let dumped = ask(&mut session, DUMP_SETTINGS).unwrap();
    assert_eq!(dumped, dump_line("settings", SETTINGS_SEED));
}

#[test]
fn seed_writes_secrets_verbatim_before_boot() {
    let mut session = Session::new().unwrap();
    assert_eq!(
        ask(&mut session, &seed_line("secrets.json", SECRETS_SEED)),
        None
    );
    assert_eq!(read_data_file(&session, "secrets.json"), SECRETS_SEED);
    let dumped = ask(&mut session, DUMP_SECRETS).unwrap();
    assert_eq!(dumped, dump_line("secrets", SECRETS_SEED));
}

#[test]
fn seed_writes_corrupt_text_verbatim() {
    let mut session = Session::new().unwrap();
    assert_eq!(
        ask(
            &mut session,
            &seed_line("settings.json", CORRUPT_SETTINGS_SEED)
        ),
        None
    );
    assert_eq!(
        read_data_file(&session, "settings.json"),
        CORRUPT_SETTINGS_SEED
    );
    assert_eq!(
        ask(
            &mut session,
            &seed_line("secrets.json", CORRUPT_SECRETS_SEED)
        ),
        None
    );
    assert_eq!(
        read_data_file(&session, "secrets.json"),
        CORRUPT_SECRETS_SEED
    );
}

#[test]
fn seed_does_not_boot_the_core() {
    let mut session = Session::new().unwrap();
    assert_eq!(
        ask(&mut session, &seed_line("settings.json", SETTINGS_SEED)),
        None
    );
    assert_eq!(
        ask(
            &mut session,
            r#"{"t":"vault_encrypt_available","value":true}"#
        ),
        None
    );
    assert_eq!(
        ask(&mut session, &seed_line("secrets.json", SECRETS_SEED)),
        None
    );
}

#[test]
fn seed_rejects_other_names_and_missing_parts_without_writing() {
    let mut session = Session::new().unwrap();
    let cases: [(String, i64); 7] = [
        (seed_line_with_id(1, &json!("history.db"), &json!("{}")), 1),
        (seed_line_with_id(2, &json!("settings"), &json!("{}")), 2),
        (json!({"t":"seed","id":3,"text":"{}"}).to_string(), 3),
        (
            json!({"t":"seed","id":4,"name":"settings.json"}).to_string(),
            4,
        ),
        (
            seed_line_with_id(5, &json!("settings.json"), &Value::Null),
            5,
        ),
        (seed_line_with_id(6, &json!("settings.json"), &json!(7)), 6),
        (seed_line_with_id(7, &json!(5), &json!("{}")), 7),
    ];
    for (line, id) in cases {
        assert_eq!(
            ask(&mut session, &line),
            Some(with_id(INVALID, id)),
            "line was: {line}"
        );
    }
    let root = session.data_root();
    assert!(!root.join("settings.json").exists());
    assert!(!root.join("secrets.json").exists());
    assert!(!root.join("history.db").exists());
}

#[test]
fn seed_after_boot_answers_seed_after_boot_before_checking_the_name() {
    let mut session = Session::new().unwrap();
    ask(
        &mut session,
        r#"{"t":"call","id":1,"channel":"settings:get","args":null}"#,
    )
    .unwrap();
    assert_eq!(
        ask(
            &mut session,
            &seed_line_with_id(2, &json!("settings.json"), &json!(SETTINGS_SEED))
        ),
        Some(with_id(SEED_AFTER_BOOT, 2))
    );
    assert_eq!(
        ask(
            &mut session,
            &seed_line_with_id(3, &json!("history.db"), &json!("{}"))
        ),
        Some(with_id(SEED_AFTER_BOOT, 3))
    );
    assert_eq!(
        ask(&mut session, &seed_line("settings.json", "{}")),
        Some(SEED_AFTER_BOOT.to_owned())
    );
}

#[test]
fn stderr_announces_the_data_dir_and_stdout_carries_only_the_transcript() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_opentranslate-harness"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let stdin = child.stdin.as_mut().unwrap();
        stdin
            .write_all(b"{\"t\":\"clock\",\"ms\":1700000000000}\n")
            .unwrap();
        stdin
            .write_all(b"{\"t\":\"call\",\"id\":1,\"channel\":\"settings:get\",\"args\":null}\n")
            .unwrap();
    }
    drop(child.stdin.take());
    let output = child.wait_with_output().unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    let transcript: Vec<&str> = stdout.lines().collect();
    assert_eq!(transcript.len(), 1, "stdout was: {stdout}");
    assert!(transcript[0].starts_with(SETTINGS_RESULT));
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    let announcements: Vec<&str> = stderr.lines().collect();
    assert_eq!(announcements.len(), 1, "stderr was: {stderr}");
    let announced: Value = serde_json::from_str(announcements[0]).unwrap();
    assert_eq!(announced.get("t").and_then(Value::as_str), Some("data_dir"));
    let path = announced.get("path").and_then(Value::as_str).unwrap();
    assert!(Path::new(path).is_absolute(), "path was: {path}");
    assert_eq!(
        announcements[0],
        format!(r#"{{"t":"data_dir","path":"{path}"}}"#)
    );
}
