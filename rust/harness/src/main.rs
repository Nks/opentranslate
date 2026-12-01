use std::io::{BufRead, BufReader, Write};
use std::process::ExitCode;

use opentranslate_harness::Session;
use serde_json::json;

fn main() -> ExitCode {
    let Ok(mut session) = Session::new() else {
        return ExitCode::FAILURE;
    };
    if announce_data_dir(&session).is_err() {
        return ExitCode::FAILURE;
    }
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut writer = stdout.lock();
    let reader = BufReader::new(stdin.lock());
    for line in reader.lines().map_while(Result::ok) {
        let mut responses: Vec<String> = Vec::new();
        if let Some(response) = session.handle_line(&line) {
            responses.push(response);
        }
        responses.extend(session.take_loose_lines());
        if responses.is_empty() {
            continue;
        }
        let joined = responses.join("\n");
        if writeln!(writer, "{joined}").is_err() {
            break;
        }
        if writer.flush().is_err() {
            break;
        }
    }
    ExitCode::SUCCESS
}

fn announce_data_dir(session: &Session) -> std::io::Result<()> {
    let announcement = json!({
        "t": "data_dir",
        "path": session.data_root().to_string_lossy(),
    });
    let stderr = std::io::stderr();
    let mut writer = stderr.lock();
    writeln!(writer, "{announcement}")?;
    writer.flush()
}
