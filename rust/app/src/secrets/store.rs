use std::sync::Arc;

use crate::error::CoreError;

pub trait SecretStore: Send + Sync {
    fn is_available(&self) -> bool;

    fn set(&self, provider_id: &str, secret: &str) -> Result<(), CoreError>;

    fn test(&self, provider_id: &str) -> Result<(bool, Option<String>), CoreError>;

    fn delete(&self, provider_id: &str) -> Result<(), CoreError>;
}

#[allow(dead_code)]
pub(crate) trait SecretRead: Send + Sync {
    fn read_secret(&self, provider_id: &str) -> Result<Option<String>, CoreError>;
}

pub type SecretReadObserver = Arc<dyn Fn(&str) + Send + Sync>;
