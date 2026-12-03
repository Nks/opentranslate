use std::time::Duration;

use tokio::io::AsyncWriteExt;
use tokio::net::TcpStream;

#[derive(Clone)]
enum BodyPlan {
    None,
    Single(Vec<u8>),
    Chunked(Vec<Vec<u8>>),
}

#[derive(Clone)]
pub(crate) struct ScriptedResponse {
    status: u16,
    headers: Vec<(String, String)>,
    body: BodyPlan,
    delay: Option<Duration>,
    part_delay: Option<Duration>,
    close_early: bool,
    without_content_length: bool,
    raw: Option<Vec<u8>>,
}

impl ScriptedResponse {
    pub(crate) fn status(status: u16) -> Self {
        Self {
            status,
            headers: Vec::new(),
            body: BodyPlan::None,
            delay: None,
            part_delay: None,
            close_early: false,
            without_content_length: false,
            raw: None,
        }
    }

    pub(crate) fn header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.to_owned(), value.to_owned()));
        self
    }

    pub(crate) fn json(mut self, text: &str) -> Self {
        self.headers
            .push(("content-type".to_owned(), "application/json".to_owned()));
        self.body = BodyPlan::Single(text.as_bytes().to_vec());
        self
    }

    pub(crate) fn text(mut self, text: &str) -> Self {
        self.headers
            .push(("content-type".to_owned(), "text/plain".to_owned()));
        self.body = BodyPlan::Single(text.as_bytes().to_vec());
        self
    }

    pub(crate) fn bytes_body(mut self, bytes: &[u8]) -> Self {
        self.body = BodyPlan::Single(bytes.to_vec());
        self
    }

    pub(crate) fn chunks(mut self, pieces: Vec<Vec<u8>>) -> Self {
        self.body = BodyPlan::Chunked(pieces);
        self
    }

    pub(crate) fn gzip_encoded(mut self) -> Self {
        self.headers
            .push(("content-encoding".to_owned(), "gzip".to_owned()));
        self
    }

    pub(crate) fn delay(mut self, duration: Duration) -> Self {
        self.delay = Some(duration);
        self
    }

    pub(crate) fn part_delay(mut self, duration: Duration) -> Self {
        self.part_delay = Some(duration);
        self
    }

    pub(crate) fn close_early(mut self) -> Self {
        self.close_early = true;
        self
    }

    pub(crate) fn no_content_length(mut self) -> Self {
        self.without_content_length = true;
        self
    }

    pub(crate) fn raw_wire(bytes: &[u8]) -> Self {
        let mut script = Self::status(200);
        script.raw = Some(bytes.to_vec());
        script
    }

    pub(crate) async fn write_all_to(&self, socket: &mut TcpStream) {
        if let Some(delay) = self.delay {
            tokio::time::sleep(delay).await;
        }
        if socket.write_all(&self.head()).await.is_err() {
            return;
        }
        if let BodyPlan::Chunked(pieces) = &self.body
            && !self.write_chunks(socket, pieces).await
        {
            return;
        }
        let _ = socket.flush().await;
        let _ = socket.shutdown().await;
    }

    async fn write_chunks(&self, socket: &mut TcpStream, pieces: &[Vec<u8>]) -> bool {
        let (body_pieces, write_terminator) = if self.close_early {
            (pieces.split_at(pieces.len().saturating_sub(1)).0, false)
        } else {
            (pieces, true)
        };
        for piece in body_pieces {
            if let Some(part_delay) = self.part_delay {
                tokio::time::sleep(part_delay).await;
            }
            let framed = format!("{:X}\r\n", piece.len()).into_bytes();
            if socket.write_all(&framed).await.is_err()
                || socket.write_all(piece).await.is_err()
                || socket.write_all(b"\r\n").await.is_err()
            {
                return false;
            }
        }
        !write_terminator || socket.write_all(b"0\r\n\r\n").await.is_ok()
    }

    fn head(&self) -> Vec<u8> {
        if let Some(raw) = &self.raw {
            return raw.clone();
        }
        let mut out = format!("HTTP/1.1 {} Result\r\n", self.status).into_bytes();
        out.extend(b"connection: close\r\n");
        for (name, value) in &self.headers {
            out.extend(format!("{name}: {value}\r\n").into_bytes());
        }
        match &self.body {
            BodyPlan::None => {
                out.extend(b"content-length: 0\r\n\r\n");
            }
            BodyPlan::Single(bytes) => {
                if self.without_content_length {
                    out.extend(b"\r\n");
                } else {
                    out.extend(format!("content-length: {}\r\n\r\n", bytes.len()).into_bytes());
                }
                out.extend(bytes.iter().copied());
            }
            BodyPlan::Chunked(_) => {
                out.extend(b"transfer-encoding: chunked\r\n\r\n");
            }
        }
        out
    }
}
