use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::error::{CoreError, ErrorParts};
use crate::secrets::backend::{InMemoryBackend, SecretBackend};
use crate::secrets::store::{SecretRead, SecretReadObserver, SecretStore};
use crate::secrets::tests::FixedClock;
use crate::secrets::vault::Vault;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "translator-rn-secrets-cases-ut-{}-{}",
        name,
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn fixed_clock() -> Arc<FixedClock> {
    Arc::new(FixedClock::new(1_700_000_000_000))
}

fn vault_over(dir: &Path) -> Vault {
    Vault::new(
        Arc::new(InMemoryBackend::accepting()),
        dir,
        fixed_clock(),
        None,
    )
}

fn watching_vault(dir: &Path, reads: &Arc<Mutex<Vec<String>>>) -> Vault {
    let reported = reads.clone();
    let observer: SecretReadObserver =
        Arc::new(move |provider_id: &str| reported.lock().unwrap().push(provider_id.to_owned()));
    Vault::new(
        Arc::new(InMemoryBackend::accepting()),
        dir,
        fixed_clock(),
        Some(observer),
    )
}

fn write_document(dir: &Path, text: &str) {
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join("secrets.json"), text).unwrap();
}

fn document_of(dir: &Path) -> String {
    std::fs::read_to_string(dir.join("secrets.json")).unwrap()
}

fn quarantined(dir: &Path) -> PathBuf {
    dir.join("secrets.json.corrupted-2023-11-14T22-13-20-000Z")
}

fn assert_cause_failure(error: &CoreError, base: &str, case: &str) {
    assert_eq!(error.category_id(), "unknown", "case: {case}");
    assert_eq!(error.error_name(), "Error", "case: {case}");
    assert_eq!(
        error.parts().app_text,
        error.parts().message,
        "case: {case}"
    );
    assert_eq!(error.parts().detail, None, "case: {case}");
    assert!(
        error
            .parts()
            .app_text
            .strip_prefix(&format!("{base}: "))
            .is_some_and(|cause| !cause.is_empty()),
        "case: {case}, text: {}",
        error.parts().app_text
    );
}

struct RefusingBackend;

fn keystore_refusal() -> CoreError {
    CoreError::Unknown(ErrorParts::with_detail(
        "Error",
        "keychain refused",
        "",
        "keychain refused",
    ))
}

impl SecretBackend for RefusingBackend {
    fn store_available(&self) -> bool {
        true
    }

    fn store(&self, _provider_id: &str, _secret: &str) -> Result<(), CoreError> {
        Err(keystore_refusal())
    }

    fn fetch(&self, _provider_id: &str) -> Result<Option<String>, CoreError> {
        Ok(None)
    }

    fn contains(&self, _provider_id: &str) -> Result<bool, CoreError> {
        Ok(false)
    }

    fn remove(&self, _provider_id: &str) -> Result<(), CoreError> {
        Err(keystore_refusal())
    }
}

struct WatchingPresenceBackend {
    present: bool,
}

impl SecretBackend for WatchingPresenceBackend {
    fn store_available(&self) -> bool {
        true
    }

    fn store(&self, _provider_id: &str, _secret: &str) -> Result<(), CoreError> {
        Ok(())
    }

    fn fetch(&self, _provider_id: &str) -> Result<Option<String>, CoreError> {
        Err(keystore_refusal())
    }

    fn contains(&self, _provider_id: &str) -> Result<bool, CoreError> {
        Ok(self.present)
    }

    fn remove(&self, _provider_id: &str) -> Result<(), CoreError> {
        Ok(())
    }
}

#[test]
fn presence_check_answers_from_attributes_without_reading_or_notifying() {
    for present in [true, false] {
        let dir = scratch(&format!("presence-{present}"));
        let reads = Arc::new(Mutex::new(Vec::new()));
        let reported = reads.clone();
        let observer: SecretReadObserver = Arc::new(move |provider_id: &str| {
            reported.lock().unwrap().push(provider_id.to_owned());
        });
        let vault = Vault::new(
            Arc::new(WatchingPresenceBackend { present }),
            &dir,
            fixed_clock(),
            Some(observer),
        );
        vault.set("google", "s").unwrap();
        let expected = if present {
            (true, Some("2023-11-14T22:13:20.000Z".to_owned()))
        } else {
            (false, None)
        };
        assert_eq!(vault.test("google").unwrap(), expected);
        assert!(reads.lock().unwrap().is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

#[test]
fn set_quarantines_a_non_object_root_and_stores_normally() {
    let dir = scratch("set-shapes");
    for text in ["null", "5", "\"hi\"", "[1,2]"] {
        write_document(&dir, text);
        let vault = vault_over(&dir);
        vault.set("google", "s").unwrap();
        assert_eq!(
            std::fs::read_to_string(quarantined(&dir)).unwrap(),
            text,
            "case: {text}"
        );
        assert_eq!(
            document_of(&dir),
            "{\n  \"google\": {\n    \"lastUpdated\": \"2023-11-14T22:13:20.000Z\"\n  }\n}",
            "case: {text}"
        );
        std::fs::remove_file(quarantined(&dir)).unwrap();
        std::fs::remove_file(dir.join("secrets.json")).unwrap();
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_damaged_root_reports_the_key_missing_on_test_and_read() {
    let dir = scratch("damaged-read");
    write_document(&dir, "null");
    let vault = vault_over(&dir);
    assert_eq!(vault.test("google").unwrap(), (false, None));
    assert_eq!(vault.read_secret("google").unwrap(), None);
    assert!(!dir.join("secrets.json").exists());
    assert_eq!(std::fs::read_to_string(quarantined(&dir)).unwrap(), "null");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn delete_quarantines_a_damaged_root_and_writes_an_empty_document() {
    let dir = scratch("damaged-delete");
    write_document(&dir, "[1,2]");
    let vault = vault_over(&dir);
    vault.delete("google").unwrap();
    assert_eq!(std::fs::read_to_string(quarantined(&dir)).unwrap(), "[1,2]");
    assert_eq!(document_of(&dir), "{}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn vault_pieces_are_send_and_sync() {
    fn assert_sync<T: Send + Sync>() {}
    assert_sync::<Vault>();
    assert_sync::<Arc<dyn SecretBackend>>();
}

#[test]
fn set_writes_no_metadata_when_the_keystore_refuses() {
    let dir = scratch("store-refusal");
    let vault = Vault::new(Arc::new(RefusingBackend), &dir, fixed_clock(), None);
    let error = vault.set("google", "s").unwrap_err();
    assert_eq!(
        (error.error_name(), error.category_id()),
        ("Error", "unknown")
    );
    assert!(!dir.join("secrets.json").exists());
}

#[test]
fn delete_keeps_the_metadata_file_when_the_keystore_refuses() {
    let dir = scratch("remove-refusal");
    write_document(&dir, r#"{"google":{"lastUpdated":"keep"}}"#);
    let vault = Vault::new(Arc::new(RefusingBackend), &dir, fixed_clock(), None);
    vault.delete("google").unwrap_err();
    assert_eq!(document_of(&dir), r#"{"google":{"lastUpdated":"keep"}}"#);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn foreign_blob_entry_reads_no_plaintext_and_keeps_the_file() {
    let dir = scratch("foreign-read");
    let original =
        r#"{"google":{"cipher":"safe-storage-bytes","lastUpdated":"2024-01-01T00:00:00.000Z"}}"#;
    write_document(&dir, original);
    let vault = vault_over(&dir);
    assert_eq!(vault.read_secret("google").unwrap(), None);
    assert_eq!(document_of(&dir), original);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn read_observer_reports_provider_ids_only_and_fires_before_a_failing_read() {
    let dir = scratch("observer");
    let reads = Arc::new(Mutex::new(Vec::new()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::create_dir_all(dir.join("secrets.json")).unwrap();
    let vault = watching_vault(&dir, &reads);
    let error = vault.read_secret("google").unwrap_err();
    assert_cause_failure(&error, "The secrets file could not be read", "failing read");
    std::fs::remove_dir(dir.join("secrets.json")).unwrap();
    vault.set("libretranslate", "topsecret").unwrap();
    assert_eq!(
        vault.read_secret("libretranslate").unwrap().as_deref(),
        Some("topsecret")
    );
    assert_eq!(reads.lock().unwrap().join(","), "google,libretranslate");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn read_observer_reports_ephemeral_reads_too() {
    let dir = scratch("observer-ephemeral");
    let reads = Arc::new(Mutex::new(Vec::new()));
    let reported = reads.clone();
    let observer: SecretReadObserver =
        Arc::new(move |provider_id: &str| reported.lock().unwrap().push(provider_id.to_owned()));
    let vault = Vault::new(
        Arc::new(InMemoryBackend::unavailable()),
        &dir,
        fixed_clock(),
        Some(observer),
    );
    vault.set("google", "s").unwrap();
    assert_eq!(vault.read_secret("google").unwrap().as_deref(), Some("s"));
    vault.delete("google").unwrap();
    assert_eq!(vault.read_secret("google").unwrap(), None);
    assert_eq!(reads.lock().unwrap().join(","), "google,google");
    assert!(!dir.join("secrets.json").exists());
}
