use serde_json::json;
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

fn set_request(payload: serde_json::Value) -> SecretsSetRequest {
    serde_json::from_value(payload).unwrap()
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
fn set_rejects_ids_outside_the_registry_as_javascript_property_keys() {
    for (payload, expected) in [
        (
            r#"{"providerId":"bogus","secret":"s"}"#,
            "Unknown provider: bogus",
        ),
        (r#"{"providerId":"","secret":"s"}"#, "Unknown provider: "),
        (r#"{"providerId":42,"secret":"s"}"#, "Unknown provider: 42"),
        (
            r#"{"providerId":null,"secret":"s"}"#,
            "Unknown provider: null",
        ),
        (
            r#"{"providerId":true,"secret":"s"}"#,
            "Unknown provider: true",
        ),
        (
            r#"{"providerId":[1,2],"secret":"s"}"#,
            "Unknown provider: 1,2",
        ),
        (
            r#"{"providerId":{"a":1},"secret":"s"}"#,
            "Unknown provider: [object Object]",
        ),
        (r#"{"secret":"s"}"#, "Unknown provider: undefined"),
        (
            r#"{"providerId":"bogus","secret":"  "}"#,
            "Unknown provider: bogus",
        ),
    ] {
        let (service, vault) = service_with_spy(true);
        let request: SecretsSetRequest = serde_json::from_str(payload).unwrap();
        let error = service.secrets_set(&request).unwrap_err();
        assert_eq!(error.category_id(), "unknown", "case: {payload}");
        assert_eq!(error.error_name(), "Error", "case: {payload}");
        assert_eq!(error.parts().app_text, expected, "case: {payload}");
        assert_eq!(error.parts().detail, None, "case: {payload}");
        assert!(vault.calls().is_empty(), "case: {payload}");
    }
}

#[test]
fn test_rejects_ids_outside_the_registry_without_vault_access() {
    for (payload, expected) in [
        (r#"{"providerId":"bogus"}"#, "Unknown provider: bogus"),
        (r#"{"providerId":""}"#, "Unknown provider: "),
        (r#"{"providerId":42}"#, "Unknown provider: 42"),
        (r"{}", "Unknown provider: undefined"),
    ] {
        let (service, vault) = service_with_spy(true);
        let request: SecretsTestRequest = serde_json::from_str(payload).unwrap();
        let error = service.secrets_test(&request).unwrap_err();
        assert_eq!(error.category_id(), "unknown", "case: {payload}");
        assert_eq!(error.error_name(), "Error", "case: {payload}");
        assert_eq!(error.parts().app_text, expected, "case: {payload}");
        assert!(vault.calls().is_empty(), "case: {payload}");
    }
}

#[test]
fn string_secrets_reach_the_vault_unchanged() {
    let (service, vault) = service_with_spy(true);
    let spaced = set_request(json!({"providerId":"libretranslate","secret":"  spaced  "}));
    service.secrets_set(&spaced).unwrap();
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
fn empty_or_whitespace_secrets_delete_instead_of_storing() {
    for secret in ["", "  ", "\t\n"] {
        let (service, vault) = service_with_spy(true);
        let request = set_request(json!({"providerId":"libretranslate","secret":secret}));
        let response = service.secrets_set(&request).unwrap();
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
    let request = set_request(json!({"providerId":"libretranslate","secret":"   "}));
    let response = service.secrets_set(&request).unwrap();
    assert_eq!((response.stored, response.ephemeral), (false, true));
    assert_eq!(
        vault.calls().as_slice(),
        [("delete".to_owned(), "libretranslate".to_owned(), None)]
    );
}

#[test]
fn non_string_secret_rejects_like_the_encrypt_binding_when_persisted() {
    for payload in [
        r#"{"providerId":"libretranslate","secret":7}"#,
        r#"{"providerId":"libretranslate","secret":true}"#,
        r#"{"providerId":"libretranslate","secret":{"a":1}}"#,
        r#"{"providerId":"libretranslate","secret":[1]}"#,
        r#"{"providerId":"libretranslate"}"#,
        r#"{"providerId":"libretranslate","secret":null}"#,
    ] {
        let (service, vault) = service_with_spy(true);
        let request: SecretsSetRequest = serde_json::from_str(payload).unwrap();
        let error = service.secrets_set(&request).unwrap_err();
        assert_eq!(error.category_id(), "unknown", "case: {payload}");
        assert_eq!(error.error_name(), "TypeError", "case: {payload}");
        assert_eq!(error.parts().app_text, "", "case: {payload}");
        assert!(error.parts().detail.is_some(), "case: {payload}");
        assert!(vault.calls().is_empty(), "case: {payload}");
    }
}

#[test]
fn ephemeral_vault_stores_anything_and_reports_ephemeral() {
    let (service, vault) = service_with_spy(false);
    let request: SecretsSetRequest =
        serde_json::from_str(r#"{"providerId":"libretranslate","secret":7}"#).unwrap();
    let response = service.secrets_set(&request).unwrap();
    assert_eq!((response.stored, response.ephemeral), (true, true));
    assert_eq!(
        first_call(&vault),
        (
            "set".to_owned(),
            "libretranslate".to_owned(),
            Some("7".to_owned())
        )
    );
}

#[test]
fn secrets_test_passes_the_registry_id_and_returns_the_vault_answer() {
    let (service, vault) = service_with_spy(true);
    let request: SecretsTestRequest =
        serde_json::from_value(json!({"providerId": "libretranslate"})).unwrap();
    let response = service.secrets_test(&request).unwrap();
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
    let set_request: SecretsSetRequest =
        serde_json::from_value(json!({"providerId":"libretranslate","secret":"s"})).unwrap();
    assert_eq!(
        service.secrets_set(&set_request).unwrap_err().error_name(),
        "SyntaxError"
    );
    let test_request: SecretsTestRequest =
        serde_json::from_value(json!({"providerId":"libretranslate"})).unwrap();
    let test_error = service.secrets_test(&test_request).unwrap_err();
    assert_eq!(test_error.error_name(), "SyntaxError");
    assert_eq!(test_error.category_id(), "unknown");
}

#[test]
fn empty_secret_delete_failure_surfaces_unchanged_through_the_channel() {
    let service = SecretsService::new(Arc::new(ThrowingVault));
    let request: SecretsSetRequest =
        serde_json::from_value(json!({"providerId":"libretranslate","secret":""})).unwrap();
    let error = service.secrets_set(&request).unwrap_err();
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
