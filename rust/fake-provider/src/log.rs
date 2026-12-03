use serde::Serialize;
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LogEntry {
    pub method: String,
    pub path: String,
}

#[derive(Default)]
pub struct FakeLog {
    entries: Vec<LogEntry>,
}

impl FakeLog {
    pub fn record(&mut self, entry: LogEntry) {
        self.entries.push(entry);
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    #[must_use]
    pub fn snapshot(&self, since: usize) -> Value {
        let window: Vec<&LogEntry> = self.entries.iter().skip(since).collect();
        serde_json::json!({
            "entries": window,
            "next": self.entries.len(),
        })
    }

    #[cfg(test)]
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }
}

#[cfg(test)]
mod tests {
    use super::{FakeLog, LogEntry};
    use serde_json::json;

    fn entry(method: &str, path: &str) -> LogEntry {
        LogEntry {
            method: method.to_owned(),
            path: path.to_owned(),
        }
    }

    #[test]
    fn snapshot_returns_entries_after_the_since_cursor() {
        let mut log = FakeLog::default();
        log.record(entry("GET", "/languages"));
        log.record(entry("POST", "/translate"));
        let first = log.snapshot(0);
        assert_eq!(
            first["entries"],
            json!([
                { "method": "GET", "path": "/languages" },
                { "method": "POST", "path": "/translate" },
            ])
        );
        assert_eq!(first["next"], 2);
        let rest = log.snapshot(1);
        assert_eq!(
            rest["entries"],
            json!([{ "method": "POST", "path": "/translate" }])
        );
        assert_eq!(rest["next"], 2);
    }

    #[test]
    fn snapshot_past_the_end_is_empty() {
        let mut log = FakeLog::default();
        log.record(entry("GET", "/languages"));
        assert_eq!(log.snapshot(9)["entries"], json!([]));
        assert_eq!(log.snapshot(9)["next"], 1);
    }

    #[test]
    fn clear_forgets_every_entry() {
        let mut log = FakeLog::default();
        log.record(entry("GET", "/languages"));
        log.clear();
        assert_eq!(log.len(), 0);
        assert_eq!(log.snapshot(0)["entries"], json!([]));
    }
}
