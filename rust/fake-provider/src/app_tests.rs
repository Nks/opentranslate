use http_body_util::{BodyExt, Full};
use hyper::body::Bytes;
use hyper::{Method, Request, Response, StatusCode};
use serde_json::{Value, json};

use crate::app::{App, since_param};

fn post(path: &str, body: &Value) -> Request<Full<Bytes>> {
    Request::builder()
        .method(Method::POST)
        .uri(format!("http://127.0.0.1{path}"))
        .body(Full::new(Bytes::from(body.to_string().into_bytes())))
        .expect("test request")
}

fn get(uri: &str) -> Request<Full<Bytes>> {
    Request::builder()
        .method(Method::GET)
        .uri(format!("http://127.0.0.1{uri}"))
        .body(Full::new(Bytes::from(Vec::new())))
        .expect("test request")
}

async fn body_text<B>(response: Response<B>) -> String
where
    B: hyper::body::Body,
    B::Error: std::fmt::Debug,
{
    String::from_utf8(
        response
            .into_body()
            .collect()
            .await
            .expect("test body")
            .to_bytes()
            .to_vec(),
    )
    .expect("utf-8 test body")
}

async fn log_entries(app: &App, since: usize) -> Vec<Value> {
    let logged = app.handle(get(&format!("/__log?since={since}"))).await;
    let snapshot: Value =
        serde_json::from_str(&body_text(logged).await).expect("log snapshot json");
    snapshot["entries"]
        .as_array()
        .expect("entries array")
        .clone()
}

fn expected_entries(array: &Value) -> Vec<Value> {
    array.as_array().expect("entries array").clone()
}

#[test]
fn the_since_parameter_defaults_to_the_start() {
    assert_eq!(since_param(""), 0);
    assert_eq!(since_param("since=3"), 3);
    assert_eq!(since_param("settle_ms=10&since=2"), 2);
    assert_eq!(since_param("since=soon"), 0);
}

#[tokio::test]
async fn a_scripted_route_answers_and_is_recorded_in_the_log() {
    let app = App::shared("http://127.0.0.1:4242".to_owned());
    let scripted = json!({
        "routes": [{ "match": "GET /languages", "status": 200, "headers": {}, "body": { "languages": ["en"] } }],
    });
    let applied = app.handle(post("/__routes", &scripted)).await;
    assert_eq!(applied.status(), StatusCode::OK);
    let answered = app.handle(get("/languages")).await;
    assert_eq!(answered.status(), StatusCode::OK);
    assert_eq!(
        answered
            .headers()
            .get("content-type")
            .and_then(|value| value.to_str().ok()),
        Some("application/json")
    );
    let missed = app.handle(get("/nothing-scripted")).await;
    assert_eq!(missed.status(), StatusCode::NOT_FOUND);
    assert_eq!(
        log_entries(&app, 0).await,
        expected_entries(&json!([
            { "method": "GET", "path": "/languages" },
            { "method": "GET", "path": "/nothing-scripted" },
        ]))
    );
}

#[tokio::test]
async fn reset_clears_routes_and_the_log() {
    let app = App::shared("http://127.0.0.1:4242".to_owned());
    app.handle(post(
        "/__routes",
        &json!({ "routes": [{ "match": "GET /languages", "status": 200, "headers": {}, "body": [] }] }),
    ))
    .await;
    app.handle(get("/languages")).await;
    let reset = app.handle(post("/__reset", &json!({}))).await;
    assert_eq!(reset.status(), StatusCode::OK);
    assert_eq!(log_entries(&app, 0).await, expected_entries(&json!([])));
    assert_eq!(
        app.handle(get("/languages")).await.status(),
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn an_invalid_route_script_is_refused_with_the_parse_error() {
    let app = App::shared("http://127.0.0.1:4242".to_owned());
    let response = app
        .handle(post(
            "/__routes",
            &json!({ "routes": [{ "match": "GET /x", "status": 200 }] }),
        ))
        .await;
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let refused: Value = serde_json::from_str(&body_text(response).await).expect("refusal json");
    assert_eq!(refused["error"], "fake: invalid route");
    assert_eq!(
        app.handle(get("/x")).await.status(),
        StatusCode::NOT_FOUND,
        "a refused script must leave no routes behind"
    );
}

#[tokio::test]
async fn only_post_serves_the_control_paths_except_the_log() {
    let app = App::shared("http://127.0.0.1:4242".to_owned());
    let response = app.handle(get("/__reset")).await;
    assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(
        app.handle(get("/__log")).await.status(),
        StatusCode::OK,
        "the log reads with GET"
    );
}

#[tokio::test]
async fn the_second_entry_shown_by_since_is_recorded_after_the_first() {
    let app = App::shared("http://127.0.0.1:4242".to_owned());
    app.handle(get("/one")).await;
    app.handle(get("/two")).await;
    assert_eq!(
        log_entries(&app, 1).await,
        expected_entries(&json!([{ "method": "GET", "path": "/two" }]))
    );
}
