use std::io::{BufRead, BufReader, Write};

const NOT_IMPLEMENTED: &str = r#"{"ok":false,"error":"not implemented"}"#;

fn handle_line(_line: &str) -> String {
    NOT_IMPLEMENTED.to_string()
}

fn main() {
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut writer = stdout.lock();
    let reader = BufReader::new(stdin.lock());
    for line in reader.lines().map_while(Result::ok) {
        let response = handle_line(&line);
        if writeln!(writer, "{response}").is_err() {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::handle_line;

    #[test]
    fn handle_line_replies_not_implemented() {
        assert_eq!(
            handle_line(r#"{"channel":"app:get-version"}"#),
            r#"{"ok":false,"error":"not implemented"}"#
        );
    }
}
