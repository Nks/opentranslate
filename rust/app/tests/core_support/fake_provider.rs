#![allow(dead_code)]

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;

#[derive(Clone)]
pub struct LoggedRequest {
    pub method: String,
    pub path: String,
    pub body: String,
    headers: Vec<(String, String)>,
}

impl LoggedRequest {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }
}

pub struct Reply {
    status: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
    gate: Option<oneshot::Receiver<()>>,
}

impl Reply {
    pub fn json(status: u16, body: &str) -> Self {
        Self {
            status,
            headers: vec![("content-type".to_owned(), "application/json".to_owned())],
            body: body.as_bytes().to_vec(),
            gate: None,
        }
    }

    pub fn text(status: u16, body: &str) -> Self {
        Self {
            status,
            headers: vec![("content-type".to_owned(), "text/plain".to_owned())],
            body: body.as_bytes().to_vec(),
            gate: None,
        }
    }

    pub fn raw(status: u16, content_type: &str, body: Vec<u8>) -> Self {
        Self {
            status,
            headers: vec![("content-type".to_owned(), content_type.to_owned())],
            body,
            gate: None,
        }
    }

    pub fn header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.to_owned(), value.to_owned()));
        self
    }

    pub fn gated(mut self, release: oneshot::Receiver<()>) -> Self {
        self.gate = Some(release);
        self
    }
}

pub struct FakeProvider {
    pub origin: String,
    queue: Arc<Mutex<VecDeque<Reply>>>,
    log: Arc<Mutex<Vec<LoggedRequest>>>,
    accept_task: tokio::task::JoinHandle<()>,
}

impl FakeProvider {
    pub async fn start(script: Vec<Reply>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let queue = Arc::new(Mutex::new(VecDeque::from(script)));
        let log = Arc::new(Mutex::new(Vec::new()));
        let accept_queue = Arc::clone(&queue);
        let accept_log = Arc::clone(&log);
        let accept_task = tokio::spawn(async move {
            loop {
                let Ok((socket, _address)) = listener.accept().await else {
                    break;
                };
                let queue = Arc::clone(&accept_queue);
                let log = Arc::clone(&accept_log);
                tokio::spawn(async move {
                    serve_connection(socket, queue, log).await;
                });
            }
        });
        Self {
            origin: format!("http://127.0.0.1:{port}"),
            queue,
            log,
            accept_task,
        }
    }

    pub fn push(&self, reply: Reply) {
        self.queue.lock().unwrap().push_back(reply);
    }

    pub fn requests(&self) -> Vec<LoggedRequest> {
        self.log.lock().unwrap().clone()
    }

    pub fn request_count(&self) -> usize {
        self.log.lock().unwrap().len()
    }

    pub fn paths(&self) -> Vec<String> {
        self.requests()
            .into_iter()
            .map(|entry| entry.path)
            .collect()
    }

    pub fn bodies(&self) -> Vec<String> {
        self.requests()
            .into_iter()
            .map(|entry| entry.body)
            .collect()
    }

    pub async fn wait_for_requests(&self, count: usize) {
        let outcome = tokio::time::timeout(Duration::from_secs(30), async {
            loop {
                if self.request_count() >= count {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await;
        assert!(outcome.is_ok(), "provider saw {count} requests");
    }
}

impl Drop for FakeProvider {
    fn drop(&mut self) {
        self.accept_task.abort();
    }
}

async fn serve_connection(
    mut socket: TcpStream,
    queue: Arc<Mutex<VecDeque<Reply>>>,
    log: Arc<Mutex<Vec<LoggedRequest>>>,
) {
    let Some(request) = read_request(&mut socket).await else {
        return;
    };
    log.lock().unwrap().push(request);
    let mut next = queue
        .lock()
        .unwrap()
        .pop_front()
        .unwrap_or_else(|| Reply::text(500, "unscripted request"));
    if let Some(release) = next.gate.take() {
        let _ = release.await;
    }
    next.write_all_to(&mut socket).await;
}

async fn read_request(socket: &mut TcpStream) -> Option<LoggedRequest> {
    let mut buffer: Vec<u8> = Vec::new();
    let mut byte = [0_u8; 1];
    loop {
        if socket.read(&mut byte).await.ok()? != 1 {
            return None;
        }
        buffer.push(byte[0]);
        if buffer.ends_with(b"\r\n\r\n") {
            break;
        }
    }
    let head_text = String::from_utf8_lossy(&buffer).into_owned();
    let mut lines = head_text
        .strip_suffix("\r\n\r\n")?
        .split("\r\n")
        .map(str::to_owned);
    let request_line = lines.next()?;
    let mut parts = request_line.split(' ');
    let method = parts.next()?.to_owned();
    let path = parts.next()?.to_owned();
    let headers: Vec<(String, String)> = lines
        .filter_map(|line| {
            let (name, value) = line.split_once(':')?;
            Some((name.trim().to_lowercase(), value.trim().to_owned()))
        })
        .collect();
    let content_length = headers
        .iter()
        .find(|(name, _)| name == "content-length")
        .and_then(|(_, value)| value.parse::<usize>().ok())
        .unwrap_or(0);
    let mut body = vec![0_u8; content_length];
    if content_length > 0 {
        socket.read_exact(&mut body).await.ok()?;
    }
    Some(LoggedRequest {
        method,
        path,
        body: String::from_utf8_lossy(&body).into_owned(),
        headers,
    })
}

impl Reply {
    async fn write_all_to(&mut self, socket: &mut TcpStream) {
        let mut out = format!("HTTP/1.1 {} Result\r\n", self.status).into_bytes();
        for (name, value) in &self.headers {
            out.extend(format!("{name}: {value}\r\n").into_bytes());
        }
        out.extend(format!("content-length: {}\r\n\r\n", self.body.len()).into_bytes());
        out.extend(self.body.iter().copied());
        let _ = socket.write_all(&out).await;
        let _ = socket.flush().await;
        let _ = socket.shutdown().await;
    }
}
