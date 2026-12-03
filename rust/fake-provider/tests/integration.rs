use std::process::Stdio;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt as _, AsyncWriteExt as _, BufReader};
use tokio::process::{Child, Command};

struct FakeChild {
    child: Child,
    origin: String,
}

async fn start_fake(args: &[&str]) -> FakeChild {
    let mut child = Command::new(env!("CARGO_BIN_EXE_opentranslate-fake-provider"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .expect("spawn fake provider");
    let stdout = child.stdout.take().expect("stdout pipe");
    let hello = BufReader::new(stdout)
        .lines()
        .next_line()
        .await
        .expect("hello line")
        .expect("one hello line");
    let parsed: Value = serde_json::from_str(&hello).expect("hello json");
    let origin = parsed
        .get("origin")
        .and_then(Value::as_str)
        .expect("hello origin")
        .to_owned();
    assert!(
        origin.starts_with("http://127.0.0.1:"),
        "the announced origin must be loopback, got {origin}"
    );
    FakeChild { child, origin }
}

async fn close_stdin(fake: &mut FakeChild) {
    if let Some(mut stdin) = fake.child.stdin.take() {
        stdin.shutdown().await.expect("close stdin pipe");
    }
}

async fn wait_exit(fake: &mut FakeChild, reason: &str) {
    let status = tokio::time::timeout(Duration::from_secs(10), fake.child.wait())
        .await
        .unwrap_or_else(|_| panic!("the fake provider never exits {reason}"))
        .expect("wait on the fake provider");
    assert!(status.success(), "the fake provider exits cleanly");
}

async fn send_sigterm(fake: &mut FakeChild) {
    let pid = fake
        .child
        .id()
        .expect("the fake provider is still running")
        .to_string();
    let killed = Command::new("kill")
        .arg("-TERM")
        .arg(&pid)
        .status()
        .await
        .expect("send SIGTERM");
    assert!(killed.success(), "kill -TERM {pid} succeeded");
}

#[tokio::test]
async fn the_announced_origin_scripts_a_route_answers_it_and_records_the_log() {
    let mut fake = start_fake(&["--stop-with-stdin"]).await;
    let client = reqwest::Client::new();
    let scripted = client
        .post(format!("{}/__routes", fake.origin))
        .json(&json!({
            "routes": [
                { "match": "GET /languages", "status": 200, "headers": {}, "body": { "languages": [{ "languageCode": "en" }] } },
                { "match": "POST /translate", "status": 500, "headers": { "X-Scripted": "boom" }, "body": { "error": { "message": "boom" } } },
            ],
        }))
        .send()
        .await
        .expect("script the routes");
    assert_eq!(scripted.status().as_u16(), 200);
    assert_eq!(
        scripted.json::<Value>().await.expect("ok json")["ok"],
        json!(true)
    );

    let languages = client
        .get(format!("{}/languages", fake.origin))
        .send()
        .await
        .expect("get the scripted languages");
    assert_eq!(languages.status().as_u16(), 200);
    assert_eq!(languages.headers()["content-type"], "application/json");
    assert_eq!(
        languages.json::<Value>().await.expect("languages json"),
        json!({ "languages": [{ "languageCode": "en" }] })
    );

    let failed = client
        .post(format!("{}/translate", fake.origin))
        .json(&json!({ "q": ["hi"] }))
        .send()
        .await
        .expect("get the scripted failure");
    assert_eq!(failed.status().as_u16(), 500);
    assert_eq!(failed.headers()["x-scripted"], "boom");

    let unscripted = client
        .get(format!("{}/nothing-scripted", fake.origin))
        .send()
        .await
        .expect("get an unscripted path");
    assert_eq!(unscripted.status().as_u16(), 404);

    let logged = client
        .get(format!("{}/__log?since=0", fake.origin))
        .send()
        .await
        .expect("read the log");
    assert_eq!(logged.status().as_u16(), 200);
    let snapshot = logged.json::<Value>().await.expect("log json");
    assert_eq!(
        snapshot["entries"],
        json!([
            { "method": "GET", "path": "/languages" },
            { "method": "POST", "path": "/translate" },
            { "method": "GET", "path": "/nothing-scripted" },
        ])
    );
    assert_eq!(snapshot["next"], 3);

    let reset = client
        .post(format!("{}/__reset", fake.origin))
        .json(&json!({}))
        .send()
        .await
        .expect("reset the fake");
    assert_eq!(reset.status().as_u16(), 200);
    let after_reset = client
        .get(format!("{}/languages", fake.origin))
        .send()
        .await
        .expect("get after reset");
    assert_eq!(after_reset.status().as_u16(), 404);

    close_stdin(&mut fake).await;
    wait_exit(&mut fake, "on closed stdin with --stop-with-stdin").await;
}

#[tokio::test]
async fn sigterm_always_exits_and_stdin_exits_only_with_the_stop_flag() {
    let mut plain = start_fake(&[]).await;
    close_stdin(&mut plain).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let still_running = plain
        .child
        .try_wait()
        .expect("poll the plain fake")
        .is_none();
    assert!(
        still_running,
        "closed stdin must not stop the fake without --stop-with-stdin"
    );
    send_sigterm(&mut plain).await;
    wait_exit(&mut plain, "on SIGTERM without the stop flag").await;

    let mut flagged = start_fake(&["--stop-with-stdin"]).await;
    let held_stdin = flagged
        .child
        .stdin
        .take()
        .expect("stdin pipe held open across the SIGTERM");
    send_sigterm(&mut flagged).await;
    wait_exit(&mut flagged, "on SIGTERM while stdin is still open").await;
    drop(held_stdin);
}
