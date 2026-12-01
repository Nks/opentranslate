use std::collections::HashMap;
use std::mem;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use opentranslate_core::SecretReadObserver;
use serde_json::Value;

use crate::call_context::current_call;
use crate::lines::{event_line, reveal_line, vault_read_line};

#[derive(Default)]
struct EffectSink {
    by_call: HashMap<u64, Vec<String>>,
    loose: Vec<String>,
}

impl EffectSink {
    fn record_read(&mut self, provider_id: &str) {
        self.record(|id| vault_read_line(id, provider_id));
    }

    fn record_reveal(&mut self, revealed: &str) {
        self.record(|id| reveal_line(id, revealed));
    }

    fn record_event(&mut self, name: &str, text: &str) {
        self.record(|_call_id| event_line(name, text));
    }

    fn record(&mut self, build: impl Fn(Option<&Value>) -> String) {
        match current_call().filter(|call| !call.id.is_null()) {
            Some(call) => {
                let line = build(Some(&call.id));
                self.by_call.entry(call.key).or_default().push(line);
            }
            None => self.loose.push(build(None)),
        }
    }
}

#[derive(Clone, Default)]
pub(crate) struct SharedEffects {
    inner: Arc<Mutex<EffectSink>>,
}

impl SharedEffects {
    pub(crate) fn observer(&self) -> SecretReadObserver {
        let sink = self.clone();
        Arc::new(move |provider_id: &str| {
            sink.record_read(provider_id);
        })
    }

    pub(crate) fn record_read(&self, provider_id: &str) {
        self.lock().record_read(provider_id);
    }

    pub(crate) fn record_reveal(&self, revealed: &str) {
        self.lock().record_reveal(revealed);
    }

    pub(crate) fn record_event(&self, name: &str, text: &str) {
        self.lock().record_event(name, text);
    }

    pub(crate) fn take_call_lines(&self, call: Option<u64>) -> Vec<String> {
        match call {
            Some(call) => self.lock().by_call.remove(&call).unwrap_or_default(),
            None => Vec::new(),
        }
    }

    pub(crate) fn take_loose_lines(&self) -> Vec<String> {
        mem::take(&mut self.lock().loose)
    }

    fn lock(&self) -> MutexGuard<'_, EffectSink> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::SharedEffects;
    use crate::call_context::{CallRef, with_call};
    use serde_json::{Value, json};
    use tokio::runtime::Runtime;

    const READ_LINE_WITH_ID: &str =
        r#"{"t":"vault_read","id":7,"provider_id":"libretranslate","field":"apiKey"}"#;
    const READ_LINE_WITHOUT_ID: &str =
        r#"{"t":"vault_read","id":null,"provider_id":"google","field":"apiKey"}"#;

    fn call_ref() -> CallRef {
        CallRef {
            key: 7.0f64.to_bits(),
            id: json!(7),
            id_text: "7".to_owned(),
        }
    }

    #[test]
    fn reads_inside_a_call_buffer_under_the_call_id() {
        let runtime = Runtime::new().expect("runtime");
        let effects = SharedEffects::default();
        let observer = effects.observer();
        runtime.block_on(with_call(Some(call_ref()), async move {
            observer("libretranslate");
        }));
        assert_eq!(
            effects.take_call_lines(Some(7.0f64.to_bits())),
            vec![READ_LINE_WITH_ID.to_owned()]
        );
    }

    #[test]
    fn reads_outside_a_call_loose_line_without_an_id() {
        let effects = SharedEffects::default();
        effects.record_read("google");
        assert_eq!(
            effects.take_loose_lines(),
            vec![READ_LINE_WITHOUT_ID.to_owned()]
        );
    }

    #[test]
    fn a_null_id_call_buffers_to_loose_lines() {
        let runtime = Runtime::new().expect("runtime");
        let effects = SharedEffects::default();
        let null_ref = CallRef {
            key: 0,
            id: Value::Null,
            id_text: String::new(),
        };
        let observer = effects.observer();
        runtime.block_on(with_call(Some(null_ref), async move {
            observer("google");
        }));
        assert_eq!(
            effects.take_loose_lines(),
            vec![READ_LINE_WITHOUT_ID.to_owned()]
        );
    }

    #[test]
    fn concurrent_calls_keep_their_buffers_apart() {
        let runtime = Runtime::new().expect("runtime");
        let effects = SharedEffects::default();
        let observer = effects.observer();
        let seven = call_ref();
        let eight = CallRef {
            key: 8.0f64.to_bits(),
            id: json!(8),
            id_text: "8".to_owned(),
        };
        runtime.block_on(async {
            tokio::join!(
                with_call(Some(seven), async {
                    observer("libretranslate");
                }),
                with_call(Some(eight), async {
                    observer("google");
                }),
            );
        });
        let first = effects.take_call_lines(Some(7.0f64.to_bits()));
        let second = effects.take_call_lines(Some(8.0f64.to_bits()));
        assert!(first.iter().all(|line| line.contains("\"id\":7")));
        assert!(second.iter().all(|line| line.contains("\"id\":8")));
    }
}
