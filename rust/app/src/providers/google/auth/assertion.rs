use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
use serde::{Deserialize, Serialize};

use super::service_account::ServiceAccount;
use super::{ASSERTION_LIFETIME_SECONDS, CLOUD_TRANSLATION_SCOPE, PRODUCTION_TOKEN_URL};

#[derive(Serialize, Deserialize)]
pub(crate) struct AssertionClaims {
    pub(crate) iss: String,
    pub(crate) scope: String,
    pub(crate) aud: String,
    pub(crate) exp: i64,
    pub(crate) iat: i64,
}

pub(crate) fn sign_assertion(account: &ServiceAccount, iat_seconds: i64) -> Result<String, String> {
    let key =
        EncodingKey::from_rsa_pem(account.private_key.as_bytes()).map_err(|err| err.to_string())?;
    let claims = AssertionClaims {
        iss: account.client_email.clone(),
        scope: CLOUD_TRANSLATION_SCOPE.to_owned(),
        aud: PRODUCTION_TOKEN_URL.to_owned(),
        exp: iat_seconds.saturating_add(ASSERTION_LIFETIME_SECONDS),
        iat: iat_seconds,
    };
    let mut header = Header::new(Algorithm::RS256);
    header.typ = None;
    encode(&header, &claims, &key).map_err(|err| err.to_string())
}
