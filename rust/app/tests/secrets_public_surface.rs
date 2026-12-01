mod secrets_harness;

use std::sync::{Arc, Mutex};

use opentranslate_core::{
    CoreError, SecretReadObserver, SecretStore, SecretsService, SecretsVault,
};
use secrets_harness::{FixedClock, TempDir, read_log, set_input, test_input};
use serde_json::json;

struct PublicVaultStub;

impl SecretStore for PublicVaultStub {
    fn is_available(&self) -> bool {
        true
    }

    fn set(&self, _provider_id: &str, _secret: &str) -> Result<(), CoreError> {
        Ok(())
    }

    fn test(&self, _provider_id: &str) -> Result<(bool, Option<String>), CoreError> {
        Ok((true, Some("2023-11-14T22:13:20.000Z".to_owned())))
    }

    fn delete(&self, _provider_id: &str) -> Result<(), CoreError> {
        Ok(())
    }
}

fn service_over_public_stub_answers_without_the_secret() {
    let service = SecretsService::new(Arc::new(PublicVaultStub));
    let stored = service
        .secrets_set(&set_input(
            json!({"providerId":"libretranslate","secret":"topsecret"}),
        ))
        .unwrap();
    assert_eq!(
        serde_json::to_value(&stored).unwrap(),
        json!({"stored": true, "ephemeral": false})
    );
    let presence = service
        .secrets_test(&test_input(json!({"providerId":"libretranslate"})))
        .unwrap();
    assert_eq!(
        serde_json::to_value(&presence).unwrap(),
        json!({"present": true, "lastUpdated": "2023-11-14T22:13:20.000Z"})
    );
}

#[test]
fn public_surface_constructs_serves_and_never_reads_plaintext() {
    service_over_public_stub_answers_without_the_secret();

    let dir = TempDir::new();
    let clock = Arc::new(FixedClock::new(1_700_000_000_000));
    let reads = Arc::new(Mutex::new(Vec::new()));
    let reported = reads.clone();
    let observer: SecretReadObserver =
        Arc::new(move |provider_id: &str| reported.lock().unwrap().push(provider_id.to_owned()));
    let vault = Arc::new(SecretsVault::in_memory(dir.path(), clock, Some(observer)));
    let service = SecretsService::new(vault.clone());
    service
        .secrets_set(&set_input(
            json!({"providerId":"libretranslate","secret":"topsecret"}),
        ))
        .unwrap();
    let presence = service
        .secrets_test(&test_input(json!({"providerId":"libretranslate"})))
        .unwrap();
    assert!(presence.present);
    vault.delete("libretranslate").unwrap();
    assert_eq!(read_log(&reads), Vec::<String>::new());
    for text in [serde_json::to_string(&presence).unwrap(), dir.file_bytes()] {
        assert!(!text.contains("topsecret"));
    }
}

#[test]
fn ephemeral_public_vault_stores_without_disk_and_without_reads() {
    let dir = TempDir::new();
    let clock = Arc::new(FixedClock::new(1_700_000_000_000));
    let vault = Arc::new(SecretsVault::ephemeral(dir.path(), clock, None));
    let service = SecretsService::new(vault);
    let stored = service
        .secrets_set(&set_input(
            json!({"providerId":"libretranslate","secret":"topsecret"}),
        ))
        .unwrap();
    assert!(stored.ephemeral);
    let presence = service
        .secrets_test(&test_input(json!({"providerId":"libretranslate"})))
        .unwrap();
    assert!(presence.present);
    assert_eq!(dir.entries(), 0);
}
