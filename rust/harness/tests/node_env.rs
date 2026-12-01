use std::io::Write;
use std::process::{Command, Stdio};

const FAKE_LINE: &[u8] = b"{\"t\":\"fake\",\"routes\":[]}\n";

fn run_harness(env: &[(&str, &str)], transcript: &[u8]) -> String {
    let mut command = Command::new(env!("CARGO_BIN_EXE_opentranslate-harness"));
    for (name, value) in env {
        command.env(name, value);
    }
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    child.stdin.as_mut().unwrap().write_all(transcript).unwrap();
    drop(child.stdin.take());
    let output = child.wait_with_output().unwrap();
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn the_fake_starts_under_the_oracle_node_program_when_named() {
    let stdout = run_harness(&[], FAKE_LINE);
    assert_eq!(stdout.trim(), "", "default node started the fake: {stdout}");
}

#[test]
fn a_missing_oracle_node_program_answers_the_port_message() {
    let stdout = run_harness(
        &[(
            "ORACLE_NODE",
            "/translator-rn-merge-hprov-definitely-not-node",
        )],
        FAKE_LINE,
    );
    assert!(
        stdout.contains("\"message\":\"oracle: fake provider did not report a port\""),
        "stdout was: {stdout}"
    );
}

#[test]
fn dead_proxy_variables_cannot_reach_the_control_client() {
    let dead_proxy = "http://127.0.0.1:1";
    let stdout = run_harness(
        &[
            ("HTTP_PROXY", dead_proxy),
            ("HTTPS_PROXY", dead_proxy),
            ("ALL_PROXY", dead_proxy),
        ],
        FAKE_LINE,
    );
    assert_eq!(
        stdout.trim(),
        "",
        "the fake line must answer nothing despite the proxy variables: {stdout}"
    );
}
