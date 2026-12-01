use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use crate::error::CoreError;
use crate::secrets::backend::SecretBackend;
use crate::secrets::store::SecretStore;
use crate::secrets::tests::FixedClock;
use crate::secrets::vault::Vault;

#[derive(Default)]
struct SequencedBackend {
    events: Mutex<Vec<String>>,
    progressed: Condvar,
}

impl SequencedBackend {
    fn events(&self) -> MutexGuard<'_, Vec<String>> {
        self.events.lock().unwrap()
    }

    fn record(&self, event: &str) {
        self.events().push(event.to_owned());
        self.progressed.notify_all();
    }

    fn wait_for(&self, event: &str) {
        let mut guard = self.events.lock().unwrap();
        while !guard.iter().any(|recorded| recorded == event) {
            guard = self.progressed.wait(guard).unwrap();
        }
    }
}

impl SecretBackend for SequencedBackend {
    fn store_available(&self) -> bool {
        true
    }

    fn store(&self, _provider_id: &str, _secret: &str) -> Result<(), CoreError> {
        self.record("store-start");
        self.wait_for("store-release");
        self.record("store-end");
        Ok(())
    }

    fn fetch(&self, _provider_id: &str) -> Result<Option<String>, CoreError> {
        Ok(None)
    }

    fn contains(&self, _provider_id: &str) -> Result<bool, CoreError> {
        self.record("contains");
        Ok(true)
    }

    fn remove(&self, _provider_id: &str) -> Result<(), CoreError> {
        Ok(())
    }
}

fn scratch_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "translator-rn-secfix-lock-ut-{}-{}",
        name,
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[test]
fn test_waits_for_the_lock_that_serializes_metadata_loads() {
    let dir = scratch_dir("test-lock");
    let backend = Arc::new(SequencedBackend::default());
    let vault = Arc::new(Vault::new(
        backend.clone(),
        &dir,
        Arc::new(FixedClock::new(1_700_000_000_000)),
        None,
    ));
    let setting = {
        let vault = vault.clone();
        thread::spawn(move || vault.set("google", "s"))
    };
    backend.wait_for("store-start");
    let testing = {
        let vault = vault.clone();
        thread::spawn(move || vault.test("google"))
    };
    thread::sleep(Duration::from_millis(250));
    assert!(
        !backend.events().iter().any(|event| event == "contains"),
        "test() must not reach the metadata load while set() holds the write lock"
    );
    backend.record("store-release");
    setting.join().unwrap().unwrap();
    let (present, last_updated) = testing.join().unwrap().unwrap();
    assert!(present);
    assert_eq!(last_updated.as_deref(), Some("2023-11-14T22:13:20.000Z"));
    assert_eq!(
        backend.events().join(","),
        "store-start,store-release,store-end,contains"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}
