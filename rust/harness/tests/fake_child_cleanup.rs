use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const SERVER_TS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/parity/fake-provider/server.ts"
);

struct FakeScript {
    dir: tempfile::TempDir,
    script: PathBuf,
    pid_file: PathBuf,
}

impl FakeScript {
    fn new(body: &str) -> Self {
        let dir = tempfile::Builder::new()
            .prefix("translator-rn-hprov-fake-script-")
            .tempdir()
            .unwrap();
        let script = dir.path().join("fake.mjs");
        let pid_file = dir.path().join("translator-rn-hprov-test-fake.pid");
        let text = format!(
            "import {{ writeFileSync }} from 'node:fs';\n\
             writeFileSync(process.env.RN_HPROV_FAKE_PID, String(process.pid));\n\
             {body}\n"
        );
        std::fs::write(&script, text).unwrap();
        Self {
            dir,
            script,
            pid_file,
        }
    }

    fn pid(&self) -> Option<u32> {
        std::fs::read_to_string(&self.pid_file)
            .ok()
            .and_then(|text| text.trim().parse::<u32>().ok())
    }

    fn alive(&self) -> bool {
        self.pid()
            .is_some_and(|pid| Path::new("/proc").join(pid.to_string()).exists())
    }
}

fn real_fake_script() -> FakeScript {
    let server = Path::new(SERVER_TS).canonicalize().unwrap();
    FakeScript::new(&format!("await import('file://{}');", server.display()))
}

fn harness_with(script: &FakeScript) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_opentranslate-harness"));
    command
        .env("ORACLE_FAKE_SERVER", &script.script)
        .env("RN_HPROV_FAKE_PID", &script.pid_file)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    command
}

fn run_harness(script: &FakeScript, transcript: &[u8]) -> (String, String, i32) {
    let mut child: Child = harness_with(script).spawn().unwrap();
    child.stdin.as_mut().unwrap().write_all(transcript).unwrap();
    drop(child.stdin.take());
    let output = child.wait_with_output().unwrap();
    (
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
        output.status.code().unwrap_or(-1),
    )
}

fn wait_until(deadline_ms: u64, check: &mut impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + Duration::from_millis(deadline_ms);
    loop {
        if check() {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn exiting_the_harness_closes_the_fakes_stdin_and_the_child_goes_away() {
    let script = real_fake_script();
    let (stdout, stderr, code) = run_harness(&script, b"{\"t\":\"fake\",\"routes\":[]}\n");
    assert_eq!(code, 0, "stdout was: {stdout} stderr was: {stderr}");
    assert_eq!(stdout.trim(), "");
    assert!(
        stderr.contains(r#""t":"data_dir""#) && stderr.contains(r#""t":"fake_origin""#),
        "stderr was: {stderr}"
    );
    assert!(
        stderr.find(r#""t":"data_dir""#).unwrap() < stderr.find(r#""t":"fake_origin""#).unwrap(),
        "data_dir must come first: {stderr}"
    );
    assert!(
        wait_until(5_000, &mut || !script.alive()),
        "the fake child must die when the harness exits"
    );
}

#[test]
fn a_missing_fake_script_answers_not_found_and_exits_cleanly() {
    let script = real_fake_script();
    let missing = script.dir.path().join("no-such-fake.mjs");
    let mut command = harness_with(&script);
    command.env("ORACLE_FAKE_SERVER", &missing);
    let mut child = command.spawn().unwrap();
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(b"{\"t\":\"fake\",\"routes\":[]}\n")
        .unwrap();
    drop(child.stdin.take());
    let output = child.wait_with_output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    assert_eq!(output.status.code(), Some(0), "stdout was: {stdout}");
    assert!(
        stdout.contains("\"message\":\"oracle: fake provider script not found: "),
        "stdout was: {stdout}"
    );
    assert!(!script.alive());
}

#[test]
fn a_fake_that_never_reports_a_port_is_killed_after_the_error_line() {
    let script = FakeScript::new("console.log('not a port line');\nsetInterval(() => {}, 1000);");
    let (stdout, stderr, code) = run_harness(&script, b"{\"t\":\"fake\",\"routes\":[]}\n");
    assert_eq!(code, 0, "stdout was: {stdout} stderr was: {stderr}");
    assert!(
        stdout.contains("\"message\":\"oracle: fake provider did not report a port"),
        "stdout was: {stdout}"
    );
    assert!(
        wait_until(10_000, &mut || !script.alive()),
        "the fake child must die on the port-error exit path"
    );
}

#[test]
fn a_second_fake_line_reroutes_without_restarting_the_child() {
    let script = real_fake_script();
    let transcript = concat!(
        "{\"t\":\"fake\",\"routes\":[]}\n",
        "{\"t\":\"fake\",\"routes\":[{\"match\":\"GET /languages\",\"status\":200,\"body\":[]}]}\n",
    );
    let (stdout, _stderr, code) = run_harness(&script, transcript.as_bytes());
    assert_eq!(code, 0, "stdout was: {stdout}");
    assert_eq!(
        stdout.trim(),
        "",
        "fake lines answer nothing and the child must stay up"
    );
    assert!(
        wait_until(5_000, &mut || !script.alive()),
        "the fake child must die when the harness exits"
    );
}
