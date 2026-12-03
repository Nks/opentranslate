use hyper::header::{CONTENT_TYPE, HeaderName, HeaderValue};
use serde_json::{Value, json};

const FAKE_ORIGIN_TOKEN: &str = "<fake>";
const DEFAULT_CONTENT_TYPE: &str = "application/json";
const REJECTED_ROUTE_FIELDS: [&str; 5] = ["times", "delay_ms", "gzip", "raw", "reset"];

#[derive(Debug)]
pub struct Route {
    method: String,
    path: String,
    status: u16,
    headers: Vec<(HeaderName, HeaderValue)>,
    declares_content_type: bool,
    body: RouteBody,
}

#[derive(Debug)]
enum RouteBody {
    Text(String),
    Json(Value),
}

impl Route {
    #[must_use]
    pub fn matches(&self, method: &str, path: &str) -> bool {
        self.method == method && self.path == path
    }

    #[must_use]
    pub fn render(&self, origin: &str) -> (u16, Vec<(HeaderName, HeaderValue)>, Vec<u8>) {
        let mut headers = self
            .headers
            .iter()
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect::<Vec<(HeaderName, HeaderValue)>>();
        let bytes = match &self.body {
            RouteBody::Text(text) => substitute_origin(text, origin).into_bytes(),
            RouteBody::Json(value) => {
                if !self.declares_content_type {
                    headers.push((CONTENT_TYPE, HeaderValue::from_static(DEFAULT_CONTENT_TYPE)));
                }
                substitute_origin(&value.to_string(), origin).into_bytes()
            }
        };
        (self.status, headers, bytes)
    }
}

fn substitute_origin(text: &str, origin: &str) -> String {
    if origin.is_empty() {
        return text.to_owned();
    }
    text.replace(FAKE_ORIGIN_TOKEN, origin)
}

pub fn parse_routes_script(body: &[u8]) -> Result<Vec<Route>, String> {
    let Ok(Value::Object(record)) = serde_json::from_slice::<Value>(body) else {
        return Err("fake: invalid routes body".to_owned());
    };
    if record.contains_key("jwt_public_key") {
        return Err("fake: unsupported script field jwt_public_key".to_owned());
    }
    let Some(candidates) = record.get("routes").and_then(Value::as_array) else {
        return Err("fake: invalid routes body".to_owned());
    };
    let mut routes = Vec::with_capacity(candidates.len());
    for candidate in candidates {
        routes.push(parse_route(candidate)?);
    }
    Ok(routes)
}

fn parse_route(candidate: &Value) -> Result<Route, String> {
    let Value::Object(record) = candidate else {
        return Err(invalid_route());
    };
    for field in REJECTED_ROUTE_FIELDS {
        if record.contains_key(field) {
            return Err(format!("fake: unsupported route field {field}"));
        }
    }
    let Some((method, path)) = record
        .get("match")
        .and_then(Value::as_str)
        .and_then(|pattern| pattern.split_once(' '))
    else {
        return Err(invalid_route());
    };
    if method.is_empty() {
        return Err(invalid_route());
    }
    let Some(status) = record
        .get("status")
        .and_then(Value::as_u64)
        .and_then(|value| u16::try_from(value).ok())
    else {
        return Err(invalid_route());
    };
    if !(100..=599).contains(&status) {
        return Err(invalid_route());
    }
    let body = match record.get("body") {
        None => return Err(invalid_route()),
        Some(Value::String(text)) => RouteBody::Text(text.clone()),
        Some(value) => RouteBody::Json(value.clone()),
    };
    let mut headers = Vec::new();
    let mut declares_content_type = false;
    if let Some(Value::Object(map)) = record.get("headers") {
        for (name, value) in map {
            let name = HeaderName::from_lowercase(name.to_lowercase().as_bytes());
            let (Some(value_text), Ok(name)) = (value.as_str(), name) else {
                return Err(invalid_route());
            };
            let Ok(value) = HeaderValue::from_str(value_text) else {
                return Err(invalid_route());
            };
            if name == CONTENT_TYPE {
                declares_content_type = true;
            }
            headers.push((name, value));
        }
    }
    Ok(Route {
        method: method.to_uppercase(),
        path: path.to_owned(),
        status,
        headers,
        declares_content_type,
        body,
    })
}

fn invalid_route() -> String {
    "fake: invalid route".to_owned()
}

pub fn error_json(message: &str) -> String {
    json!({ "error": message }).to_string()
}

#[cfg(test)]
mod tests {
    use super::parse_routes_script;
    use serde_json::json;

    fn script_bytes(body: &serde_json::Value) -> Vec<u8> {
        body.to_string().into_bytes()
    }

    fn one_route(entry: &serde_json::Value) -> Result<Vec<super::Route>, String> {
        parse_routes_script(&script_bytes(&json!({ "routes": [entry] })))
    }

    #[test]
    fn a_json_route_gains_the_default_content_type() {
        let routes = one_route(&json!({
            "match": "GET /languages", "status": 200, "headers": {}, "body": { "languages": [] },
        }))
        .expect("valid script");
        let (status, headers, _) = routes[0].render("http://127.0.0.1:1");
        assert_eq!(status, 200);
        assert_eq!(
            headers
                .iter()
                .find(|(name, _)| name.as_str() == "content-type")
                .and_then(|(_, value)| value.to_str().ok()),
            Some("application/json")
        );
    }

    #[test]
    fn a_scripted_route_matches_only_its_method_and_path() {
        let routes = one_route(&json!({
            "match": "post /translate", "status": 200, "headers": {}, "body": {},
        }))
        .expect("valid script");
        assert!(routes[0].matches("POST", "/translate"));
        assert!(!routes[0].matches("GET", "/translate"));
        assert!(!routes[0].matches("POST", "/Translate"));
    }

    #[test]
    fn a_text_body_keeps_exactly_the_scripted_headers() {
        let routes = one_route(&json!({
            "match": "GET /download_file/x.txt",
            "status": 200,
            "headers": { "Content-Type": "application/octet-stream" },
            "body": "Bonjour le monde",
        }))
        .expect("valid script");
        let (_, headers, bytes) = routes[0].render("http://127.0.0.1:1");
        assert_eq!(
            headers
                .iter()
                .filter(|(name, _)| name.as_str() == "content-type")
                .count(),
            1
        );
        assert_eq!(bytes, b"Bonjour le monde");
    }

    #[test]
    fn the_fake_origin_token_is_substituted_in_bodies() {
        let routes = one_route(&json!({
            "match": "POST /translate_file",
            "status": 200,
            "headers": {},
            "body": { "translatedFileUrl": "<fake>/download_file/0b9e.notes.txt" },
        }))
        .expect("valid script");
        let (_, _, bytes) = routes[0].render("http://127.0.0.1:4242");
        assert_eq!(
            String::from_utf8(bytes).expect("utf-8 body"),
            r#"{"translatedFileUrl":"http://127.0.0.1:4242/download_file/0b9e.notes.txt"}"#
        );
    }

    #[test]
    fn routes_without_a_body_or_a_valid_match_or_status_are_rejected() {
        assert!(
            one_route(&json!({ "match": "GET /x", "status": 200, "headers": {} })).is_err(),
            "a bodyless route must be rejected"
        );
        assert!(
            one_route(&json!({ "match": "GETX", "status": 200, "headers": {}, "body": {} }))
                .is_err(),
            "a match without a space must be rejected"
        );
        assert!(
            one_route(&json!({ "match": "GET /x", "status": 600, "headers": {}, "body": {} }))
                .is_err(),
            "a status above 599 must be rejected"
        );
        assert!(parse_routes_script(b"not json").is_err());
        assert!(parse_routes_script(&script_bytes(&json!({ "routes": {} }))).is_err());
    }

    #[test]
    fn route_fields_the_server_does_not_serve_are_rejected_by_name() {
        for field in ["times", "delay_ms", "gzip", "raw", "reset"] {
            let mut entry = json!({ "match": "GET /x", "status": 200, "headers": {}, "body": {} });
            entry
                .as_object_mut()
                .expect("object entry")
                .insert(field.to_owned(), json!(1));
            let error = one_route(&entry).expect_err("rejected");
            assert!(error.contains(field), "{error}");
        }
    }

    #[test]
    fn a_script_asked_to_verify_google_assertions_is_rejected_by_name() {
        let error = parse_routes_script(&script_bytes(&json!({
            "routes": [], "jwt_public_key": "nope",
        })))
        .expect_err("rejected");
        assert!(error.contains("jwt_public_key"), "{error}");
    }
}
