use std::collections::HashSet;

use opentranslate_core::error::CoreError;
use serde_json::Value;

use crate::lines::{call_key, library_failure, read_number, unattributed_http_text};

const PARITY_CALL_FIELD: &str = "call";

#[derive(Default)]
pub(crate) struct Attribution {
    buffered: Vec<(u64, Vec<Value>)>,
    finished: HashSet<u64>,
}

fn entry_call_key(entry: &Value) -> Option<u64> {
    match entry {
        Value::Object(map) => map
            .get(PARITY_CALL_FIELD)
            .and_then(|value| read_number(Some(value)))
            .map(call_key),
        _ => None,
    }
}

fn unattributed(entry: &Value) -> CoreError {
    library_failure("Error", &unattributed_http_text(entry))
}

impl Attribution {
    pub(crate) fn assert_attributable(&self) -> Result<(), CoreError> {
        for (call, entries) in &self.buffered {
            if let Some(first) = entries.first()
                && self.finished.contains(call)
            {
                return Err(unattributed(first));
            }
        }
        Ok(())
    }

    pub(crate) fn take_buffered(&mut self, call: Option<u64>) -> Vec<Value> {
        let Some(call) = call else {
            return Vec::new();
        };
        match self
            .buffered
            .iter()
            .position(|(buffered, _)| *buffered == call)
        {
            Some(index) => self.buffered.remove(index).1,
            None => Vec::new(),
        }
    }

    pub(crate) fn attribute(
        &mut self,
        call: Option<u64>,
        entry: &Value,
        own: &mut Vec<Value>,
    ) -> Result<(), CoreError> {
        let Some(entry_call) = entry_call_key(entry) else {
            return Err(unattributed(entry));
        };
        if call == Some(entry_call) {
            own.push(entry.clone());
            return Ok(());
        }
        if self.finished.contains(&entry_call) {
            return Err(unattributed(entry));
        }
        match self
            .buffered
            .iter_mut()
            .find(|(buffered, _)| *buffered == entry_call)
        {
            Some((_, entries)) => entries.push(entry.clone()),
            None => self.buffered.push((entry_call, vec![entry.clone()])),
        }
        Ok(())
    }

    pub(crate) fn note_drained(&mut self, call: Option<u64>) {
        if let Some(call) = call {
            self.finished.insert(call);
        }
    }

    pub(crate) fn clear(&mut self) {
        self.buffered.clear();
        self.finished.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::Attribution;
    use crate::lines::call_key;
    use serde_json::{Value, json};

    fn key(id: f64) -> u64 {
        call_key(id)
    }

    fn entry(call: Option<f64>) -> Value {
        json!({
            "method": "GET",
            "path": "/languages",
            "call": call,
        })
    }

    fn entry_without_call() -> Value {
        json!({ "method": "POST", "path": "/translate" })
    }

    fn entry_with_string_call() -> Value {
        json!({ "method": "GET", "path": "/languages", "call": "7" })
    }

    fn unattributed_message(error: &opentranslate_core::error::CoreError) -> String {
        error.parts().message.clone()
    }

    #[test]
    fn entries_of_the_draining_call_are_own() {
        let mut attribution = Attribution::default();
        let mut own: Vec<Value> = Vec::new();
        attribution
            .attribute(Some(key(7.0)), &entry(Some(7.0)), &mut own)
            .unwrap();
        assert_eq!(own.len(), 1);
    }

    #[test]
    fn entries_of_other_calls_buffer_until_their_drain() {
        let mut attribution = Attribution::default();
        let mut own: Vec<Value> = Vec::new();
        attribution
            .attribute(Some(key(7.0)), &entry(Some(8.0)), &mut own)
            .unwrap();
        assert_eq!(own, Vec::<Value>::new());
        assert_eq!(attribution.take_buffered(Some(key(8.0))).len(), 1);
        assert_eq!(
            attribution.take_buffered(Some(key(8.0))),
            Vec::<Value>::new()
        );
    }

    #[test]
    fn an_entry_without_a_call_number_fails_with_method_and_path() {
        let mut attribution = Attribution::default();
        let mut own: Vec<Value> = Vec::new();
        let error = attribution
            .attribute(Some(key(7.0)), &entry_without_call(), &mut own)
            .expect_err("a call-less entry must fail");
        assert_eq!(
            unattributed_message(&error),
            "oracle: unattributed http entry: POST /translate"
        );
        let string_call = attribution
            .attribute(Some(key(7.0)), &entry_with_string_call(), &mut own)
            .expect_err("a string call must fail");
        assert_eq!(
            unattributed_message(&string_call),
            "oracle: unattributed http entry: GET /languages"
        );
    }

    #[test]
    fn an_entry_for_a_drained_call_fails_and_buffered_ones_fail_the_next_assert() {
        let mut attribution = Attribution::default();
        let mut own: Vec<Value> = Vec::new();
        attribution
            .attribute(Some(key(7.0)), &entry(Some(9.0)), &mut own)
            .unwrap();
        attribution.note_drained(Some(key(9.0)));
        attribution
            .assert_attributable()
            .expect_err("a buffered entry for a finished call must fail");
        attribution.clear();
        let mut after_clear: Vec<Value> = Vec::new();
        attribution
            .attribute(Some(key(7.0)), &entry(Some(9.0)), &mut after_clear)
            .unwrap();
        assert_eq!(after_clear, Vec::<Value>::new());
    }

    #[test]
    fn the_first_inserted_finished_call_fails_the_assert() {
        let mut attribution = Attribution::default();
        let mut own: Vec<Value> = Vec::new();
        attribution
            .attribute(
                Some(key(7.0)),
                &json!({"method": "GET", "path": "/first", "call": 8.0}),
                &mut own,
            )
            .unwrap();
        attribution
            .attribute(
                Some(key(7.0)),
                &json!({"method": "POST", "path": "/second", "call": 9.0}),
                &mut own,
            )
            .unwrap();
        attribution.note_drained(Some(key(8.0)));
        attribution.note_drained(Some(key(9.0)));
        let error = attribution
            .assert_attributable()
            .expect_err("both buffered calls finished");
        assert_eq!(
            unattributed_message(&error),
            "oracle: unattributed http entry: GET /first"
        );
    }
}
