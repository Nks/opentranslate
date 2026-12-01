use std::fs;

use opentranslate_harness::Session;
use serde_json::Value;

const CLOCK: &str = r#"{"t":"clock","ms":1700000000000}"#;
const CLIENT_EMAIL: &str = "parity-service@translator-parity.test";

const GOOGLE_ROUTES: &str = concat!(
    r#"[{"match":"POST /token","status":200,"body":{"access_token":"fake-token","expires_in":3600,"token_type":"Bearer"}},"#,
    r#"{"match":"GET /language/translate/v2/languages","status":200,"body":"#,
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

fn service_account(session: &mut Session, name: &str, email: &str) -> Option<String> {
    ask(
        session,
        &format!(r#"{{"t":"service_account","name":"{name}","client_email":"{email}"}}"#),
    )
}

fn invalid(id: &str) -> String {
    format!(
        concat!(
            r#"{{"t":"error","id":{id},"category":"unknown","name":"Error","#,
            r#""message":"oracle: invalid request line","app_text":"oracle: invalid request line","#,
            r#""detail":null,"rendered":"[unknown] Error: oracle: invalid request line"}}"#
        ),
        id = id
    )
}

#[test]
fn malformed_service_account_lines_answer_invalid_and_do_not_boot() {
    let mut session = Session::new().unwrap();
    assert_eq!(
        ask(
            &mut session,
            r#"{"t":"service_account","name":"sa.txt","client_email":"a@b.test","id":1}"#
        ),
        Some(invalid("1"))
    );
    assert_eq!(
        ask(
            &mut session,
            r#"{"t":"service_account","name":"dir/sa.json","client_email":"a@b.test","id":2}"#
        ),
        Some(invalid("2"))
    );
    assert_eq!(
        ask(
            &mut session,
            r#"{"t":"service_account","name":"sa.json","id":3}"#
        ),
        Some(invalid("3"))
    );
    assert_eq!(
        ask(
            &mut session,
            r#"{"t":"vault_encrypt_available","value":false}"#
        ),
        None,
        "a rejected service_account line must not boot"
    );
}

#[test]
fn a_service_account_line_writes_the_credentials_file_and_stays_quiet() {
    let mut session = Session::new().unwrap();
    ask(&mut session, CLOCK);
    assert_eq!(
        service_account(&mut session, "unit-sa.json", CLIENT_EMAIL),
        None
    );
    let file: Value = serde_json::from_str(
        &fs::read_to_string(session.data_root().join("unit-sa.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(file["type"], "service_account");
    assert_eq!(file["client_email"], CLIENT_EMAIL);
    let private_key = file["private_key"].as_str().unwrap();
    assert!(
        private_key.starts_with("-----BEGIN PRIVATE KEY-----\n")
            && private_key.ends_with("-----END PRIVATE KEY-----\n"),
        "private key was: {private_key}"
    );
    assert_eq!(
        ask(
            &mut session,
            r#"{"t":"vault_encrypt_available","value":false}"#
        ),
        None,
        "a service_account line must not boot"
    );
}

#[test]
fn a_key_registered_before_the_fake_starts_makes_the_token_log_sig_ok() {
    let mut session = Session::new().unwrap();
    ask(&mut session, CLOCK);
    service_account(&mut session, "early-sa.json", CLIENT_EMAIL);
    ask(
        &mut session,
        &format!(r#"{{"t":"fake","routes":{GOOGLE_ROUTES}}}"#),
    );
    call(
        &mut session,
        1,
        "settings:update",
        r#"{"providers":{"google":{"authMode":"service-account","projectId":"fake-project","credentialsJsonPath":"<data>/early-sa.json"}}}"#,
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
        switched.contains(r#""path":"/token""#) && switched.contains(r#""sig_ok":true"#),
        "switch was: {switched}"
    );
    assert!(
        switched.contains(r#""host":"oauth2.googleapis.com""#),
        "switch was: {switched}"
    );
    let translated = call(
        &mut session,
        3,
        "translation:translate",
        r#"{"text":"Hi","source":{"mode":"auto"},"targetLanguage":"es"}"#,
    )
    .unwrap();
    assert!(
        translated.contains(r#""translatedText":"Hola""#),
        "translate was: {translated}"
    );
}

#[test]
fn a_key_registered_while_the_fake_runs_makes_the_token_log_sig_ok() {
    let mut session = Session::new().unwrap();
    ask(&mut session, CLOCK);
    ask(
        &mut session,
        &format!(r#"{{"t":"fake","routes":{GOOGLE_ROUTES}}}"#),
    );
    assert_eq!(
        service_account(&mut session, "late-sa.json", CLIENT_EMAIL),
        None,
        "registering with a running fake must answer nothing"
    );
    call(
        &mut session,
        1,
        "settings:update",
        r#"{"providers":{"google":{"authMode":"service-account","projectId":"fake-project","credentialsJsonPath":"<data>/late-sa.json"}}}"#,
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
        switched.contains(r#""path":"/token""#) && switched.contains(r#""sig_ok":true"#),
        "switch was: {switched}"
    );
}
