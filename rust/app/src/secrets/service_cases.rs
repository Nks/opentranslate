use std::sync::{Arc, Mutex};

use crate::error::{CoreError, ErrorParts};
use crate::secrets::service::SecretsService;
use crate::secrets::store::SecretStore;
use crate::types::secrets::{SecretsSetRequest, SecretsTestRequest};

struct SpyVault {
    available: bool,
    calls: Mutex<Vec<(String, String, Option<String>)>>,
}

impl SpyVault {
    fn calls(&self) -> Vec<(String, String, Option<String>)> {
        self.calls.lock().unwrap().clone()
    }
}

impl SecretStore for SpyVault {
    fn is_available(&self) -> bool {
        self.available
    }

    fn set(&self, provider_id: &str, secret: &str) -> Result<(), CoreError> {
        self.calls.lock().unwrap().push((
            "set".to_owned(),
            provider_id.to_owned(),
            Some(secret.to_owned()),
        ));
        Ok(())
    }

    fn test(&self, provider_id: &str) -> Result<(bool, Option<String>), CoreError> {
        self.calls
            .lock()
            .unwrap()
            .push(("test".to_owned(), provider_id.to_owned(), None));
        Ok((true, Some("2023-11-14T22:13:20.000Z".to_owned())))
    }

    fn delete(&self, provider_id: &str) -> Result<(), CoreError> {
        self.calls
            .lock()
            .unwrap()
            .push(("delete".to_owned(), provider_id.to_owned(), None));
        Ok(())
    }
}

fn service_with_spy(available: bool) -> (SecretsService, Arc<SpyVault>) {
    let vault = Arc::new(SpyVault {
        available,
        calls: Mutex::new(Vec::new()),
    });
    (SecretsService::new(vault.clone()), vault)
}

fn set_request(provider_id: &str, secret: &str) -> SecretsSetRequest {
    SecretsSetRequest {
        provider_id: provider_id.to_owned(),
        secret: secret.to_owned(),
    }
}

fn test_request(provider_id: &str) -> SecretsTestRequest {
    SecretsTestRequest {
        provider_id: provider_id.to_owned(),
    }
}

fn first_call(vault: &Arc<SpyVault>) -> (String, String, Option<String>) {
    vault.calls().remove(0)
}

struct ThrowingVault;

impl SecretStore for ThrowingVault {
    fn is_available(&self) -> bool {
        true
    }

    fn set(&self, _provider_id: &str, _secret: &str) -> Result<(), CoreError> {
        Err(CoreError::Unknown(ErrorParts::with_detail(
            "SyntaxError",
            "tail",
            "",
            "tail",
        )))
    }

    fn test(&self, _provider_id: &str) -> Result<(bool, Option<String>), CoreError> {
        Err(CoreError::Unknown(ErrorParts::with_detail(
            "SyntaxError",
            "tail",
            "",
            "tail",
        )))
    }

    fn delete(&self, _provider_id: &str) -> Result<(), CoreError> {
        Err(CoreError::Unknown(ErrorParts::with_detail(
            "SyntaxError",
            "tail",
            "",
            "tail",
        )))
    }
}

#[test]
fn set_rejects_ids_outside_the_registry() {
    for provider_id in ["bogus", "", "undefined", "[object Object]", "42"] {
        let (service, vault) = service_with_spy(true);
        let error = service
            .secrets_set(&set_request(provider_id, "s"))
            .unwrap_err();
        assert_eq!(error.category_id(), "unknown", "case: {provider_id:?}");
        assert_eq!(error.error_name(), "Error", "case: {provider_id:?}");
        assert_eq!(
            error.parts().app_text,
            format!("Unknown provider: {provider_id}"),
            "case: {provider_id:?}"
        );
        assert_eq!(error.parts().detail, None, "case: {provider_id:?}");
        assert!(vault.calls().is_empty(), "case: {provider_id:?}");
    }
}

#[test]
fn test_rejects_ids_outside_the_registry_without_vault_access() {
    for provider_id in ["bogus", "", "undefined"] {
        let (service, vault) = service_with_spy(true);
        let error = service
            .secrets_test(&test_request(provider_id))
            .unwrap_err();
        assert_eq!(error.category_id(), "unknown", "case: {provider_id:?}");
        assert_eq!(error.error_name(), "Error", "case: {provider_id:?}");
        assert_eq!(
            error.parts().app_text,
            format!("Unknown provider: {provider_id}"),
            "case: {provider_id:?}"
        );
        assert!(vault.calls().is_empty(), "case: {provider_id:?}");
    }
}

#[test]
fn string_secrets_reach_the_vault_unchanged() {
    let (service, vault) = service_with_spy(true);
    service
        .secrets_set(&set_request("libretranslate", "  spaced  "))
        .unwrap();
    assert_eq!(
        first_call(&vault),
        (
            "set".to_owned(),
            "libretranslate".to_owned(),
            Some("  spaced  ".to_owned())
        )
    );
}

#[test]
fn every_secret_string_stores_on_an_ephemeral_vault_too() {
    let (service, vault) = service_with_spy(false);
    let response = service
        .secrets_set(&set_request("libretranslate", "anything goes"))
        .unwrap();
    assert_eq!((response.stored, response.ephemeral), (true, true));
    assert_eq!(
        first_call(&vault),
        (
            "set".to_owned(),
            "libretranslate".to_owned(),
            Some("anything goes".to_owned())
        )
    );
}

#[test]
fn empty_or_whitespace_secrets_delete_instead_of_storing() {
    for secret in ["", "  ", "\t\n"] {
        let (service, vault) = service_with_spy(true);
        let response = service
            .secrets_set(&set_request("libretranslate", secret))
            .unwrap();
        assert_eq!(
            (response.stored, response.ephemeral),
            (false, false),
            "case: {secret:?}"
        );
        assert_eq!(
            vault.calls().as_slice(),
            [("delete".to_owned(), "libretranslate".to_owned(), None)],
            "case: {secret:?}"
        );
    }
}

#[test]
fn ephemeral_empty_secret_deletes_from_memory_and_reports_ephemeral() {
    let (service, vault) = service_with_spy(false);
    let response = service
        .secrets_set(&set_request("libretranslate", "   "))
        .unwrap();
    assert_eq!((response.stored, response.ephemeral), (false, true));
    assert_eq!(
        vault.calls().as_slice(),
        [("delete".to_owned(), "libretranslate".to_owned(), None)]
    );
}

#[test]
fn secrets_test_passes_the_registry_id_and_returns_the_vault_answer() {
    let (service, vault) = service_with_spy(true);
    let response = service
        .secrets_test(&test_request("libretranslate"))
        .unwrap();
    let (_, provider_id, _) = first_call(&vault);
    assert_eq!(provider_id, "libretranslate");
    assert!(response.present);
    assert_eq!(
        response.last_updated.as_deref(),
        Some("2023-11-14T22:13:20.000Z")
    );
}

#[test]
fn vault_errors_surface_unchanged_through_the_channels() {
    let service = SecretsService::new(Arc::new(ThrowingVault));
    assert_eq!(
        service
            .secrets_set(&set_request("libretranslate", "s"))
            .unwrap_err()
            .error_name(),
        "SyntaxError"
    );
    let test_error = service
        .secrets_test(&test_request("libretranslate"))
        .unwrap_err();
    assert_eq!(test_error.error_name(), "SyntaxError");
    assert_eq!(test_error.category_id(), "unknown");
}

#[test]
fn empty_secret_delete_failure_surfaces_unchanged_through_the_channel() {
    let service = SecretsService::new(Arc::new(ThrowingVault));
    let error = service
        .secrets_set(&set_request("libretranslate", ""))
        .unwrap_err();
    assert_eq!(error.category_id(), "unknown");
    assert_eq!(error.error_name(), "SyntaxError");
    assert_eq!(error.parts().message, "tail");
    assert_eq!(error.parts().app_text, "");
    assert_eq!(error.parts().detail.as_deref(), Some("tail"));
}

#[test]
fn service_is_send_and_sync() {
    fn assert_sync<T: Send + Sync>() {}
    assert_sync::<SecretsService>();
}
