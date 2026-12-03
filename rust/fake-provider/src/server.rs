use std::convert::Infallible;
use std::io::Write as _;
use std::sync::Arc;

use hyper::body::Incoming;
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper::{Request, Response};
use hyper_util::rt::TokioIo;
use serde_json::json;
use tokio::io::AsyncReadExt as _;
use tokio::net::TcpListener;
use tokio::signal::unix::{SignalKind, signal};

use crate::app::App;

pub async fn run(stop_with_stdin: bool) -> Result<(), String> {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(|error| format!("cannot bind 127.0.0.1: {error}"))?;
    let address = listener
        .local_addr()
        .map_err(|error| format!("cannot read bound address: {error}"))?;
    let origin = format!("http://127.0.0.1:{}", address.port());
    announce_origin(&origin)?;
    let app = App::shared(origin);
    let mut terminate = signal(SignalKind::terminate())
        .map_err(|error| format!("cannot watch SIGTERM: {error}"))?;
    if stop_with_stdin {
        tokio::select! {
            accepted = accept_forever(listener, app) => return accepted,
            () = stdin_end() => {}
            _ = terminate.recv() => {}
        }
    } else {
        tokio::select! {
            accepted = accept_forever(listener, app) => return accepted,
            _ = terminate.recv() => {}
        }
    }
    Ok(())
}

async fn accept_forever(listener: TcpListener, app: Arc<App>) -> Result<(), String> {
    loop {
        match listener.accept().await {
            Ok((stream, _peer)) => {
                let service_app = Arc::clone(&app);
                tokio::spawn(async move {
                    let io = TokioIo::new(stream);
                    let service = service_fn(move |request: Request<Incoming>| {
                        let conn_app = Arc::clone(&service_app);
                        async move {
                            Ok::<Response<http_body_util::Full<hyper::body::Bytes>>, Infallible>(
                                conn_app.handle(request).await,
                            )
                        }
                    });
                    let _ = http1::Builder::new().serve_connection(io, service).await;
                });
            }
            Err(error) => return Err(format!("accept failed: {error}")),
        }
    }
}

async fn stdin_end() {
    let mut sink = Vec::new();
    let _ = tokio::io::stdin().read_to_end(&mut sink).await;
}

fn announce_origin(origin: &str) -> Result<(), String> {
    let line = json!({ "origin": origin }).to_string();
    let stdout = std::io::stdout();
    let mut handle = stdout.lock();
    handle
        .write_all(line.as_bytes())
        .and_then(|()| handle.write_all(b"\n"))
        .and_then(|()| handle.flush())
        .map_err(|error| format!("cannot announce origin: {error}"))
}
