use std::sync::Arc;

use serde_json::Value;

use crate::error::{CoreError, ErrorParts};
use crate::secrets::store::SecretStore;
use crate::types::js_template_string;
use crate::types::secrets::{
    SecretsSetRequest, SecretsSetResponse, SecretsTestRequest, SecretsTestResponse,
};

const CORE_ENCRYPT_MESSAGE: &str = "safeStorage.encryptString requires a string";

/// The channel surface for `secrets:set` and `secrets:test`; the vault does
/// the storage, this layer converts request fields the way JavaScript does.
pub struct SecretsService {
    vault: Arc<dyn SecretStore>,
}

impl SecretsService {
    /// Wraps the injected vault (keychain-backed in production, in-memory for
    /// tests and the parity harness).
    #[must_use]
    pub fn new(vault: Arc<dyn SecretStore>) -> Self {
        Self { vault }
    }

    /// `secrets:set`: reports `stored: true` unless it throws; `ephemeral`
    /// reflects keystore availability captured at vault construction.
    ///
    /// # Errors
    /// The core's `TypeError` for non-string secrets in persisted mode (the
    /// Electron binding text varies, so the core authored this one), and the
    /// vault's corrupt-file and store failures.
    pub fn secrets_set(
        &self,
        request: &SecretsSetRequest,
    ) -> Result<SecretsSetResponse, CoreError> {
        let ephemeral = !self.vault.is_available();
        let secret = secret_text(request.secret.as_ref(), ephemeral)?;
        self.vault
            .set(&key_text(request.provider_id.as_ref()), &secret)?;
        Ok(SecretsSetResponse {
            stored: true,
            ephemeral,
        })
    }

    /// `secrets:test`: presence and stored `lastUpdated`, never the secret.
    ///
    /// # Errors
    /// The vault's corrupt-file and keystore lookup failures.
    pub fn secrets_test(
        &self,
        request: &SecretsTestRequest,
    ) -> Result<SecretsTestResponse, CoreError> {
        let (present, last_updated) = self.vault.test(&key_text(request.provider_id.as_ref()))?;
        Ok(SecretsTestResponse {
            present,
            last_updated,
        })
    }
}

fn key_text(provider_id: Option<&Value>) -> String {
    js_template_string(provider_id)
}

fn secret_text(secret: Option<&Value>, ephemeral: bool) -> Result<String, CoreError> {
    if let Some(Value::String(text)) = secret {
        return Ok(text.clone());
    }
    if ephemeral {
        return Ok(js_template_string(secret));
    }
    Err(core_encrypt_rejection())
}

fn core_encrypt_rejection() -> CoreError {
    CoreError::Unknown(ErrorParts::with_detail(
        "TypeError",
        CORE_ENCRYPT_MESSAGE,
        "",
        CORE_ENCRYPT_MESSAGE,
    ))
}

#[cfg(test)]
mod tests {
    use super::SecretsService;
    use crate::error::{CoreError, ErrorParts};
    use crate::secrets::store::SecretStore;
    use crate::types::secrets::{SecretsSetRequest, SecretsTestRequest};
    use serde_json::json;
    use std::sync::{Arc, Mutex};

    struct SpyVault {
        available: bool,
        calls: Mutex<Vec<(String, Option<String>)>>,
    }

    impl SecretStore for SpyVault {
        fn is_available(&self) -> bool {
            self.available
        }

        fn set(&self, provider_id: &str, secret: &str) -> Result<(), CoreError> {
            self.calls
                .lock()
                .unwrap()
                .push((provider_id.to_owned(), Some(secret.to_owned())));
            Ok(())
        }

        fn test(&self, provider_id: &str) -> Result<(bool, Option<String>), CoreError> {
            self.calls
                .lock()
                .unwrap()
                .push((provider_id.to_owned(), None));
            Ok((true, Some("2023-11-14T22:13:20.000Z".to_owned())))
        }

        fn delete(&self, _provider_id: &str) -> Result<(), CoreError> {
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

    fn first_call(vault: &Arc<SpyVault>) -> (String, Option<String>) {
        vault.calls.lock().unwrap()[0].clone()
    }

    #[test]
    fn provider_ids_become_javascript_property_keys() {
        for (payload, expected) in [
            (r#"{"providerId":"google","secret":"s"}"#, "google"),
            (r#"{"providerId":42,"secret":"s"}"#, "42"),
            (r#"{"providerId":null,"secret":"s"}"#, "null"),
            (r#"{"providerId":true,"secret":"s"}"#, "true"),
            (r#"{"providerId":[1,2],"secret":"s"}"#, "1,2"),
            (r#"{"providerId":{"a":1},"secret":"s"}"#, "[object Object]"),
            (r#"{"secret":"s"}"#, "undefined"),
        ] {
            let (service, vault) = service_with_spy(true);
            let request: SecretsSetRequest = serde_json::from_str(payload).unwrap();
            let response = service.secrets_set(&request).unwrap();
            assert_eq!((response.stored, response.ephemeral), (true, false));
            assert_eq!(first_call(&vault).0, expected, "case: {payload}");
        }
    }

    #[test]
    fn string_secrets_reach_the_vault_unchanged() {
        let (service, vault) = service_with_spy(true);
        let empty: SecretsSetRequest =
            serde_json::from_str(r#"{"providerId":"g","secret":""}"#).unwrap();
        service.secrets_set(&empty).unwrap();
        assert_eq!(first_call(&vault), ("g".to_owned(), Some(String::new())));
        let (service, vault) = service_with_spy(true);
        let spaced: SecretsSetRequest =
            serde_json::from_str(r#"{"providerId":"g","secret":"  spaced  "}"#).unwrap();
        service.secrets_set(&spaced).unwrap();
        assert_eq!(
            first_call(&vault),
            ("g".to_owned(), Some("  spaced  ".to_owned()))
        );
    }

    #[test]
    fn non_string_secret_rejects_like_the_encrypt_binding_when_persisted() {
        for payload in [
            r#"{"providerId":"g","secret":7}"#,
            r#"{"providerId":"g","secret":true}"#,
            r#"{"providerId":"g","secret":{"a":1}}"#,
            r#"{"providerId":"g","secret":[1]}"#,
            r#"{"providerId":"g"}"#,
            r#"{"providerId":"g","secret":null}"#,
        ] {
            let (service, vault) = service_with_spy(true);
            let request: SecretsSetRequest = serde_json::from_str(payload).unwrap();
            let error = service.secrets_set(&request).unwrap_err();
            assert_eq!(error.category_id(), "unknown", "case: {payload}");
            assert_eq!(error.error_name(), "TypeError", "case: {payload}");
            assert_eq!(error.parts().app_text, "", "case: {payload}");
            assert!(error.parts().detail.is_some(), "case: {payload}");
            assert!(vault.calls.lock().unwrap().is_empty(), "case: {payload}");
        }
    }

    #[test]
    fn ephemeral_vault_stores_anything_and_reports_ephemeral() {
        let (service, vault) = service_with_spy(false);
        let request: SecretsSetRequest =
            serde_json::from_str(r#"{"providerId":"g","secret":7}"#).unwrap();
        let response = service.secrets_set(&request).unwrap();
        assert_eq!((response.stored, response.ephemeral), (true, true));
        assert_eq!(first_call(&vault), ("g".to_owned(), Some("7".to_owned())));
    }

    #[test]
    fn secrets_test_passes_the_converted_key_and_returns_the_vault_answer() {
        let (service, vault) = service_with_spy(true);
        let request: SecretsTestRequest =
            serde_json::from_value(json!({"providerId": 42})).unwrap();
        let response = service.secrets_test(&request).unwrap();
        assert_eq!(first_call(&vault).0, "42");
        assert!(response.present);
        assert_eq!(
            response.last_updated.as_deref(),
            Some("2023-11-14T22:13:20.000Z")
        );
    }

    #[test]
    fn vault_errors_surface_unchanged_through_the_channels() {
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
                Ok(())
            }
        }

        let service = SecretsService::new(Arc::new(ThrowingVault));
        let set_request: SecretsSetRequest =
            serde_json::from_value(json!({"providerId":"g","secret":"s"})).unwrap();
        assert_eq!(
            service.secrets_set(&set_request).unwrap_err().error_name(),
            "SyntaxError"
        );
        let test_request: SecretsTestRequest = serde_json::from_value(json!({})).unwrap();
        assert_eq!(
            service
                .secrets_test(&test_request)
                .unwrap_err()
                .category_id(),
            "unknown"
        );
    }

    #[test]
    fn service_is_send_and_sync() {
        fn assert_sync<T: Send + Sync>() {}
        assert_sync::<SecretsService>();
    }
}
