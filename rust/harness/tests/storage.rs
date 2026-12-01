use opentranslate_harness::Session;

const CLOCK: &str = r#"{"t":"clock","ms":1700000000000}"#;
const UUID_A: &str = r#"{"t":"uuid","value":"5f7f0d2a-0000-4000-8000-00000000000a"}"#;

fn ask(session: &mut Session, line: &str) -> Option<String> {
    session.handle_line(line)
}

fn call(session: &mut Session, id: i64, channel: &str, args: &str) -> Option<String> {
    ask(
        session,
        &format!(r#"{{"t":"call","id":{id},"channel":"{channel}","args":{args}}}"#),
    )
}

fn pinned_session() -> Session {
    let mut session = Session::new().unwrap();
    ask(&mut session, CLOCK);
    ask(&mut session, UUID_A);
    session
}

#[test]
fn settings_get_answers_the_default_snapshot() {
    let mut session = pinned_session();
    let response = call(&mut session, 1, "settings:get", "null").unwrap();
    assert!(response.starts_with(r#"{"t":"result","id":1,"result":{"app":"#));
    assert!(response.contains(r#""launchAtStartup":false"#));
    assert!(response.contains(r#""debounceMs":350"#));
    assert!(response.contains(r#""historyEnabled":true"#));
    assert!(response.contains(r#""providers":{"google":"#));
}

#[test]
fn settings_update_then_get_then_reset_round_trip() {
    let mut session = pinned_session();
    let updated = call(
        &mut session,
        1,
        "settings:update",
        r#"{"app":{"debounceMs":600}}"#,
    )
    .unwrap();
    assert!(updated.starts_with(r#"{"t":"result","id":1,"result":{"app":"#));
    assert!(updated.contains(r#""debounceMs":600"#));
    let fetched = call(&mut session, 2, "settings:get", "null").unwrap();
    assert!(fetched.contains(r#""debounceMs":600"#));
    let reset = call(&mut session, 3, "settings:reset", "null").unwrap();
    assert!(reset.contains(r#""debounceMs":350"#));
}

#[test]
fn settings_update_rejects_invalid_app_patch() {
    let mut session = pinned_session();
    let response = call(
        &mut session,
        4,
        "settings:update",
        r#"{"app":{"theme":"neon"}}"#,
    )
    .unwrap();
    assert!(response.starts_with(
        r#"{"t":"error","id":4,"category":"unknown","name":"Error","message":"Invalid settings update at app.theme: "#
    ));
    assert!(response.contains(r#""app_text":"Invalid settings update at app.theme: ""#));
    assert!(!response.contains(r#""detail":null"#));
}

#[test]
fn settings_update_rejects_an_invalid_known_provider_slice() {
    let mut session = pinned_session();
    let response = call(
        &mut session,
        5,
        "settings:update",
        r#"{"providers":{"libretranslate":{"endpoint":42}}}"#,
    )
    .unwrap();
    assert!(response.starts_with(
        r#"{"t":"error","id":5,"category":"unknown","name":"Error","message":"Invalid settings patch for provider "#
    ));
    assert!(
        response.contains(
            "\"app_text\":\"Invalid settings patch for provider \\\"libretranslate\\\": \""
        )
    );
    assert!(!response.contains("\"detail\":null"));
}

#[test]
fn settings_update_drops_provider_slices_outside_the_registry_like_the_oracle() {
    let mut session = pinned_session();
    let response = call(
        &mut session,
        6,
        "settings:update",
        r#"{"providers":{"bogus":{}}}"#,
    )
    .unwrap();
    assert!(response.starts_with(r#"{"t":"result","id":6,"result":{"app":"#));
    assert!(!response.contains("bogus"));
}

#[test]
fn settings_pick_file_cancel_answers_null_without_validation() {
    let mut session = pinned_session();
    ask(&mut session, r#"{"t":"dialog","cancel":true}"#);
    assert_eq!(
        call(&mut session, 6, "settings:pick-file", "{}"),
        Some(r#"{"t":"result","id":6,"result":{"filePath":null}}"#.to_owned())
    );
}

#[test]
fn settings_pick_file_cancel_default_when_queue_empty() {
    let mut session = pinned_session();
    assert_eq!(
        call(&mut session, 7, "settings:pick-file", "null"),
        Some(r#"{"t":"result","id":7,"result":{"filePath":null}}"#.to_owned())
    );
}

#[test]
fn settings_pick_file_unvalidated_passes_the_path() {
    let mut session = pinned_session();
    ask(&mut session, r#"{"t":"dialog","path":"/tmp/picked.json"}"#);
    let response = call(&mut session, 8, "settings:pick-file", "{}").unwrap();
    assert!(response.contains(r#""filePath":"/tmp/picked.json""#));
    assert!(!response.contains("validation"));
}

#[test]
fn settings_pick_file_validated_missing_file_reports_unreadable() {
    let mut session = pinned_session();
    ask(
        &mut session,
        r#"{"t":"dialog","path":"/tmp/translator-rn-harness-missing-sa.json"}"#,
    );
    let response = call(
        &mut session,
        9,
        "settings:pick-file",
        r#"{"validate":"google-service-account"}"#,
    )
    .unwrap();
    assert!(response.contains(r#""validation":{"ok":false,"error":"unreadable"}"#));
}

#[test]
fn settings_pick_file_validated_bad_json_reports_in_band() {
    let mut session = pinned_session();
    let root = Session::new().unwrap();
    let file = root.data_root().join("bad-service-account.json");
    std::fs::write(&file, b"{\"client_email\":\"a@b.c\"").unwrap();
    ask(
        &mut session,
        &format!(
            r#"{{"t":"dialog","path":"{}"}}"#,
            file.to_str().unwrap_or_default()
        ),
    );
    let response = call(
        &mut session,
        10,
        "settings:pick-file",
        r#"{"validate":"google-service-account"}"#,
    )
    .unwrap();
    assert!(response.contains(r#""validation":{"ok":false,"error":"File is not valid JSON."}"#));
}
