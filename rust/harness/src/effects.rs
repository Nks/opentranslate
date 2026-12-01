use std::mem;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use opentranslate_core::SecretReadObserver;
use serde_json::Value;

use crate::lines::vault_read_line;

#[derive(Default)]
struct EffectSink {
    current_id: Option<Value>,
    lines: Vec<String>,
    loose: Vec<String>,
}

impl EffectSink {
    fn record_read(&mut self, provider_id: &str) {
        match &self.current_id {
            Some(id) => self.lines.push(vault_read_line(Some(id), provider_id)),
            None => self.loose.push(vault_read_line(None, provider_id)),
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

    pub(crate) fn begin_call(&self, id: Option<&Value>) {
        let mut sink = self.lock();
        sink.current_id = id.cloned();
        sink.lines.clear();
    }

    pub(crate) fn take_call_lines(&self) -> Vec<String> {
        let mut sink = self.lock();
        sink.current_id = None;
        mem::take(&mut sink.lines)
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
    use serde_json::json;

    const READ_LINE_WITH_ID: &str =
        r#"{"t":"vault_read","id":7,"provider_id":"libretranslate","field":"apiKey"}"#;
    const READ_LINE_WITHOUT_ID: &str =
        r#"{"t":"vault_read","id":null,"provider_id":"google","field":"apiKey"}"#;

    #[test]
    fn reads_inside_a_call_buffer_under_the_call_id() {
        let effects = SharedEffects::default();
        effects.begin_call(Some(&json!(7)));
        effects.record_read("libretranslate");
        assert_eq!(
            effects.take_call_lines(),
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
    fn begin_call_drops_the_previous_call_lines() {
        let effects = SharedEffects::default();
        effects.begin_call(Some(&json!(7)));
        effects.record_read("libretranslate");
        effects.begin_call(Some(&json!(8)));
        assert_eq!(effects.take_call_lines(), Vec::<String>::new());
    }

    #[test]
    fn observer_closure_records_into_the_shared_sink() {
        let effects = SharedEffects::default();
        let observer = effects.observer();
        effects.begin_call(Some(&json!(7)));
        observer("libretranslate");
        assert_eq!(
            effects.take_call_lines(),
            vec![READ_LINE_WITH_ID.to_owned()]
        );
    }
}
