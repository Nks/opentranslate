use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::io::AsyncReadExt;
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;

use super::server_script::ScriptedResponse;

#[derive(Clone)]
pub(crate) struct CapturedRequest {
    pub(crate) method: String,
    pub(crate) path: String,
    pub(crate) headers: Vec<(String, String)>,
    pub(crate) body: Vec<u8>,
}

impl CapturedRequest {
    pub(crate) fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }

    pub(crate) fn body_text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

pub(crate) struct FakeServer {
    pub(crate) base_url: String,
    queue: Arc<Mutex<VecDeque<ScriptedResponse>>>,
    log: Arc<Mutex<Vec<CapturedRequest>>>,
    accept_task: JoinHandle<()>,
}

impl FakeServer {
    pub(crate) fn push_response(&self, response: ScriptedResponse) {
        self.queue.lock().unwrap().push_back(response);
    }

    pub(crate) fn requests(&self) -> Vec<CapturedRequest> {
        self.log.lock().unwrap().clone()
    }

    pub(crate) fn request_count(&self) -> usize {
        self.log.lock().unwrap().len()
    }

    pub(crate) fn url_for(&self, path: &str) -> String {
        format!("{}{path}", self.base_url)
    }

    pub(crate) async fn closed(self) {
        self.accept_task.abort();
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

impl Drop for FakeServer {
    fn drop(&mut self) {
        self.accept_task.abort();
    }
}

pub(crate) async fn fake_server(responses: Vec<ScriptedResponse>) -> FakeServer {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let queue = Arc::new(Mutex::new(VecDeque::from(responses)));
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
    FakeServer {
        base_url: format!("http://127.0.0.1:{port}"),
        queue,
        log,
        accept_task,
    }
}

async fn serve_connection(
    mut socket: TcpStream,
    queue: Arc<Mutex<VecDeque<ScriptedResponse>>>,
    log: Arc<Mutex<Vec<CapturedRequest>>>,
) {
    let Some(request) = read_request(&mut socket).await else {
        return;
    };
    log.lock().unwrap().push(request);
    let next = queue
        .lock()
        .unwrap()
        .pop_front()
        .unwrap_or_else(|| ScriptedResponse::status(500).text("unscripted request"));
    next.write_all_to(&mut socket).await;
}

async fn read_request(socket: &mut TcpStream) -> Option<CapturedRequest> {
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
    Some(CapturedRequest {
        method,
        path,
        headers,
        body,
    })
}
