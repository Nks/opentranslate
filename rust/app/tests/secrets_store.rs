mod secrets_harness;

use std::sync::Arc;

use opentranslate_core::{SecretStore, SecretsService, SecretsVault};
use secrets_harness::{
    FixedClock, START_ISO, TempDir, build_harness, persisted_harness, read_log, set_input,
    test_input,
};
use serde_json::{Value, json};

#[test]
fn delete_clears_secret_and_metadata_and_rewrites_the_file() {
    let h = persisted_harness();
    h.service
        .secrets_set(&set_input(
            json!({"providerId":"libretranslate","secret":"s"}),
        ))
        .unwrap();
    h.vault.delete("libretranslate").unwrap();
    assert_eq!(h.dir.file_bytes(), "{}");
    let presence = h
        .service
        .secrets_test(&test_input(json!({"providerId":"libretranslate"})))
        .unwrap();
    assert!(!presence.present);
    h.vault.delete("ghost").unwrap();
    assert_eq!(h.dir.file_bytes(), "{}");
    assert_eq!(read_log(&h.reads), Vec::<String>::new());
}

#[test]
fn delete_on_a_fresh_vault_creates_an_empty_metadata_file() {
    let dir = TempDir::new();
    let clock = Arc::new(FixedClock::new(1_700_000_000_000));
    let vault = SecretsVault::in_memory(dir.path(), clock, None);
    vault.delete("libretranslate").unwrap();
    assert_eq!(dir.file_bytes(), "{}");
}

#[test]
fn every_public_operation_reads_no_plaintext() {
    let h = persisted_harness();
    h.service
        .secrets_set(&set_input(
            json!({"providerId":"libretranslate","secret":"plain"}),
        ))
        .unwrap();
    let presence = h
        .service
        .secrets_test(&test_input(json!({"providerId":"libretranslate"})))
        .unwrap();
    assert!(presence.present);
    assert_eq!(presence.last_updated.as_deref(), Some(START_ISO));
    h.vault.delete("libretranslate").unwrap();
    assert_eq!(read_log(&h.reads), Vec::<String>::new());
}

#[test]
fn an_ephemeral_vault_stores_in_memory_and_never_reads_or_writes_a_file() {
    let h = build_harness(true);
    h.service
        .secrets_set(&set_input(
            json!({"providerId":"libretranslate","secret":"memory"}),
        ))
        .unwrap();
    let presence = h
        .service
        .secrets_test(&test_input(json!({"providerId":"libretranslate"})))
        .unwrap();
    assert!(presence.present);
    assert_eq!(h.dir.entries(), 0);
    assert_eq!(read_log(&h.reads), Vec::<String>::new());
}

#[test]
fn first_set_creates_a_missing_data_directory() {
    let base = TempDir::new();
    let nested = base.path().join("opentranslate-desktop");
    let clock = Arc::new(FixedClock::new(1_700_000_000_000));
    let vault = Arc::new(SecretsVault::in_memory(&nested, clock, None));
    let service = SecretsService::new(vault);
    service
        .secrets_set(&set_input(
            json!({"providerId":"libretranslate","secret":"s"}),
        ))
        .unwrap();
    assert!(nested.join("secrets.json").exists());
}

#[test]
fn metadata_is_read_fresh_on_every_call() {
    let h = persisted_harness();
    h.service
        .secrets_set(&set_input(
            json!({"providerId":"libretranslate","secret":"s"}),
        ))
        .unwrap();
    h.dir
        .write_file(r#"{"libretranslate":{"lastUpdated":"hand-edited"}}"#);
    let presence = h
        .service
        .secrets_test(&test_input(json!({"providerId":"libretranslate"})))
        .unwrap();
    assert!(presence.present);
    assert_eq!(presence.last_updated.as_deref(), Some("hand-edited"));
    assert_ne!(presence.last_updated.as_deref(), Some(START_ISO));
}

#[test]
fn concurrent_sets_of_two_providers_keep_both_entries() {
    let h = persisted_harness();
    let handles: Vec<_> = ["google", "libretranslate"]
        .iter()
        .map(|provider_id| {
            let vault = h.vault.clone();
            std::thread::spawn(move || vault.set(provider_id, "s"))
        })
        .collect();
    for handle in handles {
        handle.join().unwrap().unwrap();
    }
    let parsed: Value = serde_json::from_str(&h.dir.file_bytes()).unwrap();
    let entries = parsed.as_object().unwrap();
    assert!(entries.contains_key("google"), "file: {parsed}");
    assert!(entries.contains_key("libretranslate"), "file: {parsed}");
}

#[test]
fn persisted_secret_survives_a_new_service_over_the_same_vault() {
    let h = persisted_harness();
    h.service
        .secrets_set(&set_input(
            json!({"providerId":"libretranslate","secret":"s"}),
        ))
        .unwrap();
    let second = SecretsService::new(h.vault.clone());
    let presence = second
        .secrets_test(&test_input(json!({"providerId":"libretranslate"})))
        .unwrap();
    assert!(presence.present);
    assert_eq!(presence.last_updated.as_deref(), Some(START_ISO));
    assert_eq!(read_log(&h.reads), Vec::<String>::new());
}
