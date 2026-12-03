use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use http_body_util::{BodyExt, Full};
use hyper::body::Bytes;
use hyper::header::{CONTENT_TYPE, HeaderValue};
use hyper::{Method, Request, Response, StatusCode};
use serde_json::json;

use crate::log::{FakeLog, LogEntry};
use crate::routes::{error_json, parse_routes_script};

const CONTROL_PATHS: [&str; 3] = ["/__routes", "/__log", "/__reset"];

#[derive(Default)]
struct Inner {
    routes: Vec<crate::routes::Route>,
    log: FakeLog,
}

pub struct App {
    origin: String,
    inner: Mutex<Inner>,
}

impl App {
    #[must_use]
    pub fn new(origin: String) -> Self {
        Self {
            origin,
            inner: Mutex::new(Inner::default()),
        }
    }

    #[must_use]
    pub fn shared(origin: String) -> Arc<Self> {
        Arc::new(Self::new(origin))
    }

    fn state(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub async fn handle<B>(&self, request: Request<B>) -> Response<Full<Bytes>>
    where
        B: hyper::body::Body,
        B::Error: std::fmt::Display,
    {
        let method = request.method().clone();
        let path = request.uri().path().to_owned();
        let query = request.uri().query().unwrap_or_default().to_owned();
        if CONTROL_PATHS.contains(&path.as_str()) {
            if path == "/__log" {
                let snapshot = self.state().log.snapshot(since_param(&query));
                return json_response(StatusCode::OK, snapshot.to_string());
            }
            if method != Method::POST {
                return json_response(
                    StatusCode::METHOD_NOT_ALLOWED,
                    error_json("fake: control paths need POST"),
                );
            }
            return self.handle_control(&path, request).await;
        }
        if let Err(error) = collect_body(request).await {
            return json_response(StatusCode::BAD_REQUEST, error_json(&error));
        }
        self.state().log.record(LogEntry {
            method: method.as_str().to_owned(),
            path: path.clone(),
        });
        let state = self.state();
        let route = state
            .routes
            .iter()
            .find(|route| route.matches(method.as_str(), &path))
            .map(|route| route.render(&self.origin));
        drop(state);
        match route {
            Some((status, headers, bytes)) => {
                let mut response = Response::new(Full::new(Bytes::from(bytes)));
                *response.status_mut() =
                    StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
                for (name, value) in headers {
                    response.headers_mut().insert(name, value);
                }
                response
            }
            None => json_response(StatusCode::NOT_FOUND, error_json("fake: no route")),
        }
    }

    async fn handle_control<B>(&self, path: &str, request: Request<B>) -> Response<Full<Bytes>>
    where
        B: hyper::body::Body,
        B::Error: std::fmt::Display,
    {
        let body = match collect_body(request).await {
            Ok(body) => body,
            Err(error) => return json_response(StatusCode::BAD_REQUEST, error_json(&error)),
        };
        if path == "/__routes" {
            return match parse_routes_script(&body) {
                Ok(routes) => {
                    self.state().routes = routes;
                    ok_response()
                }
                Err(error) => json_response(StatusCode::BAD_REQUEST, error_json(&error)),
            };
        }
        let mut state = self.state();
        state.routes.clear();
        state.log.clear();
        ok_response()
    }
}

pub(crate) fn since_param(query: &str) -> usize {
    form_urlencoded::parse(query.as_bytes())
        .find(|(name, _)| name == "since")
        .and_then(|(_, value)| value.parse::<usize>().ok())
        .unwrap_or(0)
}

async fn collect_body<B>(request: Request<B>) -> Result<Vec<u8>, String>
where
    B: hyper::body::Body,
    B::Error: std::fmt::Display,
{
    let (_, body) = request.into_parts();
    let collected = body
        .collect()
        .await
        .map_err(|error| format!("fake: body read failed: {error}"))?;
    Ok(collected.to_bytes().to_vec())
}

fn ok_response() -> Response<Full<Bytes>> {
    json_response(StatusCode::OK, json!({ "ok": true }).to_string())
}

fn json_response(status: StatusCode, body: String) -> Response<Full<Bytes>> {
    let mut response = Response::new(Full::new(Bytes::from(body.into_bytes())));
    *response.status_mut() = status;
    response
        .headers_mut()
        .insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    response
}
