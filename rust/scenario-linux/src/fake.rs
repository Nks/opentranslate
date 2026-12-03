use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use serde_json::{Map, Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::process::{Child, Command};

use crate::procctl;
use crate::scenario::FakeRoute;
use crate::timeouts;

pub struct FakeProvider {
    child: Child,
    pub origin: String,
}

impl FakeProvider {
    pub async fn start(fake_binary: &Path, routes: &[FakeRoute]) -> Result<Self, String> {
        let mut child = Command::new(fake_binary)
            .arg("--stop-with-stdin")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(|error| {
                format!(
                    "fake provider spawn failed for {}: {error}",
                    fake_binary.display()
                )
            })?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "fake provider: no stdout pipe".to_owned())?;
        let hello = tokio::time::timeout(
            timeouts::PROVIDER_HELLO_TIMEOUT,
            BufReader::new(stdout).lines().next_line(),
        )
        .await
        .map_err(|_| "fake provider: hello line timed out".to_owned())?
        .map_err(|error| format!("fake provider: hello read failed: {error}"))?
        .ok_or_else(|| "fake provider: stdout closed before hello".to_owned())?;
        let parsed: Value = serde_json::from_str(&hello)
            .map_err(|_| format!("fake provider: bad hello line {hello:?}"))?;
        let origin = parsed
            .get("origin")
            .and_then(Value::as_str)
            .filter(|text| text.starts_with("http://127.0.0.1:"))
            .ok_or_else(|| format!("fake provider: bad hello line {hello:?}"))?;
        let provider = Self {
            child,
            origin: origin.to_owned(),
        };
        provider.apply_routes(routes).await?;
        Ok(provider)
    }

    pub async fn apply_routes(&self, routes: &[FakeRoute]) -> Result<(), String> {
        let body = json!({ "routes": serialize_routes(routes) }).to_string();
        let request = format!(
            "POST /__routes HTTP/1.1\r\nhost: 127.0.0.1\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
            body.len()
        );
        let (status, response_body) = self.exchange(&request).await?;
        if (200..=299).contains(&status) {
            return Ok(());
        }
        Err(format!(
            "fake provider rejected the script: POST /__routes status {status}: {response_body}"
        ))
    }

    pub async fn request_paths(&self) -> Vec<String> {
        let request = "GET /__log?since=0 HTTP/1.1\r\nhost: 127.0.0.1\r\nconnection: close\r\n\r\n";
        match self.exchange(request).await {
            Ok((_status, body)) => parse_log_paths(&body),
            Err(error) => {
                eprintln!("fake provider log: {error}");
                Vec::new()
            }
        }
    }

    async fn exchange(&self, request: &str) -> Result<(u16, String), String> {
        let port = self
            .origin
            .rsplit(':')
            .next()
            .and_then(|text| text.parse::<u16>().ok())
            .ok_or_else(|| "fake provider: origin without port".to_owned())?;
        let call = tokio::time::timeout(timeouts::PROVIDER_ROUTES_TIMEOUT, async {
            let mut stream = TcpStream::connect(("127.0.0.1", port))
                .await
                .map_err(|error| format!("fake provider connect: {error}"))?;
            stream
                .write_all(request.as_bytes())
                .await
                .map_err(|error| format!("fake provider write: {error}"))?;
            let mut response = Vec::new();
            tokio::io::AsyncReadExt::read_to_end(&mut stream, &mut response)
                .await
                .map_err(|error| format!("fake provider read: {error}"))?;
            Ok::<Vec<u8>, String>(response)
        });
        let response = call
            .await
            .map_err(|_| "fake provider: request timed out".to_owned())??;
        Ok((extract_status(&response), extract_body(&response)))
    }

    pub async fn stop(&mut self) {
        if let Some(mut stdin) = self.child.stdin.take() {
            let _ = stdin.shutdown().await;
        }
        if wait_grace(&mut self.child, timeouts::PROVIDER_TERM_GRACE).await {
            return;
        }
        procctl::terminate(&mut self.child, timeouts::PROVIDER_STOP_TIMEOUT).await;
    }
}

async fn wait_grace(child: &mut Child, grace: Duration) -> bool {
    tokio::time::timeout(grace, child.wait())
        .await
        .is_ok_and(|result| result.is_ok())
}

#[must_use]
pub fn extract_status(response: &[u8]) -> u16 {
    String::from_utf8_lossy(response)
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|code| code.parse::<u16>().ok())
        .unwrap_or(0)
}

#[must_use]
pub fn extract_body(response: &[u8]) -> String {
    let head_end = response
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .map_or(0, |position| position + 4);
    let (head, body) = response.split_at(head_end);
    let head = String::from_utf8_lossy(head).to_lowercase();
    if head.contains("transfer-encoding: chunked") {
        return String::from_utf8_lossy(&decode_chunked_bytes(body)).into_owned();
    }
    String::from_utf8_lossy(body).into_owned()
}

fn find_crlf(bytes: &[u8]) -> Option<usize> {
    bytes.windows(2).position(|window| window == b"\r\n")
}

#[must_use]
pub fn decode_chunked_bytes(body: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut rest = body;
    while let Some(line_end) = find_crlf(rest) {
        let Some(size) = std::str::from_utf8(&rest[..line_end])
            .ok()
            .and_then(|line| usize::from_str_radix(line.trim(), 16).ok())
        else {
            break;
        };
        if size == 0 {
            break;
        }
        let Some(data) = rest.get(line_end + 2..) else {
            break;
        };
        let take = size.min(data.len());
        out.extend_from_slice(&data[..take]);
        let after = data.get(take + 2..).unwrap_or_default();
        rest = after;
    }
    out
}

#[must_use]
pub fn parse_log_paths(body: &str) -> Vec<String> {
    let Ok(value) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(entries) = value.get("entries").and_then(Value::as_array) else {
        return Vec::new();
    };
    entries
        .iter()
        .filter_map(|entry| {
            let method = entry.get("method").and_then(Value::as_str)?;
            let path = entry.get("path").and_then(Value::as_str)?;
            Some(format!("{method} {path}"))
        })
        .collect()
}

#[must_use]
pub fn serialize_routes(routes: &[FakeRoute]) -> Vec<Value> {
    routes
        .iter()
        .map(|route| {
            let mut wire = Map::new();
            wire.insert("match".to_owned(), json!(route.pattern));
            wire.insert("status".to_owned(), json!(route.status));
            wire.insert("headers".to_owned(), Value::Object(route.headers.clone()));
            if !route.raw
                && let Some(body) = &route.body
            {
                wire.insert("body".to_owned(), body.clone());
            }
            if let Some(times) = route.times {
                wire.insert("times".to_owned(), json!(times));
            }
            if let Some(delay_ms) = route.delay_ms {
                wire.insert("delay_ms".to_owned(), json!(delay_ms));
            }
            if route.gzip {
                wire.insert("gzip".to_owned(), json!(true));
            }
            if route.raw {
                wire.insert("raw".to_owned(), json!(true));
            }
            Value::Object(wire)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{extract_body, extract_status, parse_log_paths};

    #[test]
    fn status_line_code_is_read_and_garbage_reads_zero() {
        assert_eq!(extract_status(b"HTTP/1.1 404 Not Found\r\n\r\n"), 404);
        assert_eq!(extract_status(b"HTTP/1.1 200 OK\r\na: b\r\n\r\n"), 200);
        assert_eq!(extract_status(b"not a response"), 0);
        assert_eq!(extract_status(b""), 0);
    }

    #[test]
    fn parses_method_and_path_from_log_body() {
        let body = r#"{"entries":[{"method":"GET","path":"/languages","host":"x"},{"method":"POST","path":"/translate"}],"next":2}"#;
        assert_eq!(
            parse_log_paths(body),
            vec!["GET /languages".to_owned(), "POST /translate".to_owned()]
        );
    }

    #[test]
    fn malformed_or_missing_log_body_yields_no_paths() {
        assert_eq!(parse_log_paths("nope"), Vec::<String>::new());
        assert_eq!(parse_log_paths("{}"), Vec::<String>::new());
    }

    #[test]
    fn chunked_reassembles_body() {
        let raw = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n4\r\nWiki\r\n5\r\npedia\r\n0\r\n\r\n";
        assert_eq!(extract_body(raw), "Wikipedia");
    }

    #[test]
    fn chunked_reassembles_multibyte_split_across_chunks() {
        let raw = b"h: x\r\nTransfer-Encoding: chunked\r\n\r\n1\r\n\xc3\r\n1\r\n\xa9\r\n0\r\n\r\n";
        assert_eq!(extract_body(raw), "é");
    }

    #[test]
    fn plain_body_returned_as_is() {
        assert_eq!(extract_body(b"a: b\r\n\r\nhello"), "hello");
        assert_eq!(extract_body(b"hello"), "hello");
    }
}
