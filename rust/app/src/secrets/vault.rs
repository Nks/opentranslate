use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

use serde_json::{Map, Value};

use crate::Clock;
use crate::error::CoreError;
use crate::secrets::backend::SecretBackend;
use crate::secrets::metadata::MetadataFile;
use crate::secrets::poisoned;
use crate::secrets::store::{SecretRead, SecretReadObserver, SecretStore};

#[derive(Clone)]
struct EphemeralEntry {
    #[allow(dead_code)]
    secret: String,
    last_updated: String,
}

/// The vault behind `secrets:set` and `secrets:test`: secrets live in the
/// injected keystore, per-provider `lastUpdated` lives in `secrets.json` as
/// today's file shape minus the cipher, and with no keystore reachable the
/// vault degrades to in-memory-only operation like today's vault without
/// encryption.
pub(crate) struct Vault {
    backend: Arc<dyn SecretBackend>,
    available: bool,
    clock: Arc<dyn Clock>,
    metadata: MetadataFile,
    #[allow(dead_code)]
    on_read: Option<SecretReadObserver>,
    ephemeral: Mutex<HashMap<String, EphemeralEntry>>,
    write_lock: Mutex<()>,
}

impl Vault {
    /// Builds the vault over the keystore, reading availability once like
    /// today's vault construction.
    pub(crate) fn new(
        backend: Arc<dyn SecretBackend>,
        data_dir: &Path,
        clock: Arc<dyn Clock>,
        on_read: Option<SecretReadObserver>,
    ) -> Self {
        let available = backend.store_available();
        let metadata = MetadataFile::new(data_dir, clock.clone());
        Self {
            backend,
            available,
            clock,
            metadata,
            on_read,
            ephemeral: Mutex::new(HashMap::new()),
            write_lock: Mutex::new(()),
        }
    }

    fn ephemeral_lock(&self) -> Result<MutexGuard<'_, HashMap<String, EphemeralEntry>>, CoreError> {
        self.ephemeral
            .lock()
            .map_err(|_| poisoned("ephemeral secret map"))
    }

    fn write_gate(&self) -> Result<MutexGuard<'_, ()>, CoreError> {
        self.write_lock
            .lock()
            .map_err(|_| poisoned("metadata write"))
    }

    #[allow(dead_code)]
    fn notify_read(&self, provider_id: &str) {
        if let Some(observer) = &self.on_read {
            observer(provider_id);
        }
    }
}

impl SecretStore for Vault {
    fn is_available(&self) -> bool {
        self.available
    }

    fn set(&self, provider_id: &str, secret: &str) -> Result<(), CoreError> {
        let _write = self.write_gate()?;
        let last_updated = self.clock.now_iso();
        if !self.available {
            self.ephemeral_lock()?.insert(
                provider_id.to_owned(),
                EphemeralEntry {
                    secret: secret.to_owned(),
                    last_updated,
                },
            );
            return Ok(());
        }
        self.backend.store(provider_id, secret)?;
        let document = self.metadata.load()?;
        let entries = document.write_property(provider_id, metadata_entry(&last_updated))?;
        self.metadata.persist(&entries)
    }

    fn test(&self, provider_id: &str) -> Result<(bool, Option<String>), CoreError> {
        if !self.available {
            let held = self.ephemeral_lock()?.get(provider_id).cloned();
            return Ok(match held {
                None => (false, None),
                Some(entry) => (true, Some(entry.last_updated)),
            });
        }
        let last_updated = {
            let _load = self.write_gate()?;
            let document = self.metadata.load()?;
            entry_last_updated(document.read_property(provider_id)?)
        };
        if !self.backend.contains(provider_id)? {
            return Ok((false, None));
        }
        Ok((true, last_updated))
    }

    fn delete(&self, provider_id: &str) -> Result<(), CoreError> {
        let _write = self.write_gate()?;
        if !self.available {
            self.ephemeral_lock()?.remove(provider_id);
            return Ok(());
        }
        self.backend.remove(provider_id)?;
        let document = self.metadata.load()?;
        if let Some(entries) = document.remove_property(provider_id)? {
            self.metadata.persist(&entries)?;
        }
        Ok(())
    }
}

impl SecretRead for Vault {
    fn read_secret(&self, provider_id: &str) -> Result<Option<String>, CoreError> {
        self.notify_read(provider_id);
        if !self.available {
            return Ok(self
                .ephemeral_lock()?
                .get(provider_id)
                .map(|entry| entry.secret.clone()));
        }
        {
            let _load = self.write_gate()?;
            let document = self.metadata.load()?;
            document.read_property(provider_id)?;
        }
        self.backend.fetch(provider_id)
    }
}

fn metadata_entry(last_updated: &str) -> Value {
    let mut entry = Map::new();
    entry.insert(
        "lastUpdated".to_owned(),
        Value::String(last_updated.to_owned()),
    );
    Value::Object(entry)
}

fn entry_last_updated(entry: Option<&Value>) -> Option<String> {
    entry
        .and_then(Value::as_object)
        .and_then(|fields| fields.get("lastUpdated"))
        .and_then(Value::as_str)
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::Vault;
    use crate::Clock;
    use crate::secrets::backend::InMemoryBackend;
    use crate::secrets::store::{SecretRead, SecretStore};
    use crate::secrets::tests::FixedClock;
    use std::path::PathBuf;
    use std::sync::Arc;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "translator-rn-secrets-vault-ut-{}-{}",
            name,
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn clock() -> Arc<FixedClock> {
        Arc::new(FixedClock::new(1_700_000_000_000))
    }

    fn vault(name: &str) -> (Vault, PathBuf, Arc<FixedClock>) {
        let dir = scratch(name);
        let clock = clock();
        let vault = Vault::new(
            Arc::new(InMemoryBackend::accepting()),
            &dir,
            clock.clone(),
            None,
        );
        (vault, dir, clock)
    }

    #[test]
    fn ephemeral_vault_writes_nothing_and_answers_from_memory() {
        let dir = scratch("ephemeral");
        let clock = clock();
        let vault = Vault::new(
            Arc::new(InMemoryBackend::unavailable()),
            &dir,
            clock.clone(),
            None,
        );
        assert!(!vault.is_available());
        vault.set("google", "s").unwrap();
        assert_eq!(vault.test("google").unwrap(), (true, Some(clock.now_iso())));
        assert!(!dir.join("secrets.json").exists());
        vault.delete("google").unwrap();
        assert_eq!(vault.test("google").unwrap(), (false, None));
    }

    #[test]
    fn persisted_vault_answers_present_only_from_the_keystore() {
        let (vault, dir, _clock) = vault("keystore-presence");
        vault.set("google", "s").unwrap();
        assert!(vault.test("google").unwrap().0);
        vault.backend.remove("google").unwrap();
        assert_eq!(vault.test("google").unwrap(), (false, None));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn read_secret_returns_plaintext_in_both_modes() {
        let (vault, dir, _clock) = vault("read");
        assert_eq!(vault.read_secret("google").unwrap(), None);
        vault.set("google", "plain").unwrap();
        assert_eq!(
            vault.read_secret("google").unwrap().as_deref(),
            Some("plain")
        );
        vault.delete("google").unwrap();
        assert_eq!(vault.read_secret("google").unwrap(), None);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn corrupt_metadata_is_quarantined_and_the_call_succeeds() {
        let (vault, dir, _clock) = vault("corrupt");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("secrets.json"), "{x").unwrap();
        vault.set("google", "s").unwrap();
        vault.delete("google").unwrap();
        vault.test("google").unwrap();
        let quarantined = dir.join("secrets.json.corrupted-2023-11-14T22-13-20-000Z");
        assert_eq!(std::fs::read_to_string(&quarantined).unwrap(), "{x");
        assert_eq!(
            std::fs::read_to_string(dir.join("secrets.json")).unwrap(),
            "{}"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn concurrent_sets_keep_both_provider_entries() {
        let (vault, dir, _clock) = vault("concurrent");
        let vault = std::sync::Arc::new(vault);
        let handles: Vec<_> = ["google", "libretranslate"]
            .iter()
            .map(|provider_id| {
                let vault = vault.clone();
                std::thread::spawn(move || vault.set(provider_id, "s"))
            })
            .collect();
        for handle in handles {
            handle.join().unwrap().unwrap();
        }
        let document: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(dir.join("secrets.json")).unwrap())
                .unwrap();
        let entries = document.as_object().unwrap();
        assert!(entries.contains_key("google"));
        assert!(entries.contains_key("libretranslate"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
