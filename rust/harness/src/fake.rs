use std::io::Write;
use std::process::{Child, ChildStdin};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use opentranslate_core::error::CoreError;
use opentranslate_core::types::js_json::to_js_json;
use serde_json::{Map, Value};

use crate::attribution::Attribution;
use crate::child::{spawn_fake, terminate};
use crate::lines::{
    FAKE_LOG_MESSAGE, FAKE_PORT_MESSAGE, FAKE_ROUTES_MESSAGE, field, http_effect_line,
    library_failure, read_number, read_string,
};

const LOG_SETTLE_MS: u64 = 50;

#[derive(Default)]
pub(crate) struct FakeOrigin {
    origin: Mutex<Option<String>>,
}

impl FakeOrigin {
    pub(crate) fn current(&self) -> Option<String> {
        Self::lock(&self.origin).clone()
    }

    fn set(&self, origin: &str) {
        *Self::lock(&self.origin) = Some(origin.to_owned());
    }

    fn clear(&self) {
        *Self::lock(&self.origin) = None;
    }

    fn lock(mutex: &Mutex<Option<String>>) -> MutexGuard<'_, Option<String>> {
        mutex.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub(crate) struct FakeProvider {
    origin: Option<String>,
    origin_state: Arc<FakeOrigin>,
    client: reqwest::Client,
    child: Option<Child>,
    child_stdin: Option<ChildStdin>,
    cursor: f64,
    attribution: Attribution,
    jwt_public_key: Option<String>,
}

impl FakeProvider {
    pub(crate) fn new(origin_state: Arc<FakeOrigin>) -> Result<Self, std::io::Error> {
        let client = reqwest::Client::builder()
            .no_proxy()
            .build()
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        Ok(Self {
            origin: None,
            origin_state,
            client,
            child: None,
            child_stdin: None,
            cursor: 0.0,
            attribution: Attribution::default(),
            jwt_public_key: None,
        })
    }

    #[must_use]
    pub(crate) fn origin(&self) -> Option<String> {
        self.origin.clone()
    }

    pub(crate) async fn apply_routes(
        &mut self,
        routes: Option<&Value>,
        jwt_public_key: Option<&Value>,
    ) -> Result<String, CoreError> {
        let body_text = self.routes_body(routes, jwt_public_key)?;
        if self.child.is_none() {
            self.start()?;
        }
        let Some(origin) = self.origin.clone() else {
            return Err(library_failure("Error", FAKE_PORT_MESSAGE));
        };
        let response = self
            .client
            .post(format!("{origin}/__routes"))
            .body(body_text)
            .send()
            .await
            .map_err(|error| routes_failure(&error.to_string()))?;
        if !response.status().is_success() {
            let text = response
                .text()
                .await
                .map_err(|error| routes_failure(&error.to_string()))?;
            return Err(routes_failure(&text));
        }
        Ok(origin)
    }

    pub(crate) async fn register_jwt_public_key(
        &mut self,
        public_key_pem: &str,
    ) -> Result<(), CoreError> {
        self.jwt_public_key = Some(public_key_pem.to_owned());
        let Some(origin) = self.origin.clone() else {
            return Ok(());
        };
        let response = self
            .client
            .post(format!("{origin}/__jwt_key"))
            .body(jwt_key_body(public_key_pem))
            .send()
            .await
            .map_err(|error| library_failure("Error", &error.to_string()))?;
        if !response.status().is_success() {
            let text = response
                .text()
                .await
                .map_err(|error| library_failure("Error", &error.to_string()))?;
            return Err(routes_failure(&format!("jwt key {text}")));
        }
        Ok(())
    }

    pub(crate) async fn take_http_effect_lines(
        &mut self,
        call: Option<u64>,
        fallback_id: Option<&Value>,
    ) -> Result<Vec<String>, CoreError> {
        if self.child.is_none() {
            return Ok(Vec::new());
        }
        self.attribution.assert_attributable()?;
        self.attribution.note_drained(call);
        let Some(origin) = self.origin.clone() else {
            return Err(library_failure("Error", FAKE_LOG_MESSAGE));
        };
        let since = to_js_json(&Value::from(self.cursor));
        let page: Value = self
            .client
            .get(format!(
                "{origin}/__log?since={since}&settle_ms={LOG_SETTLE_MS}"
            ))
            .send()
            .await
            .map_err(|error| library_failure("Error", &error.to_string()))?
            .json()
            .await
            .map_err(|error| library_failure("Error", &error.to_string()))?;
        let Some(entries) = field(&page, "entries").and_then(Value::as_array) else {
            return Err(library_failure("Error", FAKE_LOG_MESSAGE));
        };
        let Some(next) = read_number(field(&page, "next")) else {
            return Err(library_failure("Error", FAKE_LOG_MESSAGE));
        };
        let mut own = self.attribution.take_buffered(call);
        for entry in entries {
            self.attribution.attribute(call, entry, &mut own)?;
        }
        self.cursor = next;
        Ok(own
            .iter()
            .filter_map(|entry| http_effect_line(fallback_id, entry))
            .collect())
    }

    pub(crate) fn stop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let stdin = self.child_stdin.take();
            terminate(&mut child, stdin);
        }
        self.origin = None;
        self.origin_state.clear();
        self.cursor = 0.0;
        self.attribution.clear();
        self.jwt_public_key = None;
    }

    fn start(&mut self) -> Result<(), CoreError> {
        let (child, stdin, port) = spawn_fake()?;
        let origin = format!("http://127.0.0.1:{port}");
        self.origin = Some(origin.clone());
        self.origin_state.set(&origin);
        self.child = Some(child);
        self.child_stdin = Some(stdin);
        self.cursor = 0.0;
        self.attribution.clear();
        announce_fake_origin(&origin);
        Ok(())
    }

    fn routes_body(
        &self,
        routes: Option<&Value>,
        jwt_public_key: Option<&Value>,
    ) -> Result<String, CoreError> {
        let Some(Value::Array(routes)) = routes else {
            return Err(library_failure("Error", FAKE_ROUTES_MESSAGE));
        };
        let mut body = Map::new();
        body.insert("routes".to_owned(), Value::Array(routes.clone()));
        let explicit = read_string(jwt_public_key).unwrap_or("");
        let effective_key = if explicit.is_empty() {
            self.jwt_public_key.as_deref().unwrap_or("")
        } else {
            explicit
        };
        if !effective_key.is_empty() {
            body.insert(
                "jwt_public_key".to_owned(),
                Value::String(effective_key.to_owned()),
            );
        }
        Ok(to_js_json(&Value::Object(body)))
    }
}

impl Drop for FakeProvider {
    fn drop(&mut self) {
        self.stop();
    }
}

fn routes_failure(detail: &str) -> CoreError {
    library_failure("Error", &format!("{FAKE_ROUTES_MESSAGE}: {detail}"))
}

fn jwt_key_body(public_key_pem: &str) -> String {
    let mut body = Map::new();
    body.insert(
        "jwt_public_key".to_owned(),
        Value::String(public_key_pem.to_owned()),
    );
    to_js_json(&Value::Object(body))
}

fn announce_fake_origin(origin: &str) {
    let mut announcement = Map::new();
    announcement.insert("t".to_owned(), Value::String("fake_origin".to_owned()));
    announcement.insert("origin".to_owned(), Value::String(origin.to_owned()));
    let stderr = std::io::stderr();
    let mut writer = stderr.lock();
    let _ = writeln!(writer, "{}", to_js_json(&Value::Object(announcement)));
    let _ = writer.flush();
}
