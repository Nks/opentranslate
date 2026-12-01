use aws_lc_rs::encoding::AsDer as _;
use aws_lc_rs::signature::KeyPair as _;
use base64::Engine as _;
use opentranslate_core::error::CoreError;
use serde_json::{Map, Value};

use crate::lines::{INVALID_LINE_MESSAGE, error_line, library_failure, plain_error, read_string};
use crate::session::Session;

const CREDENTIALS_FILE_SUFFIX: &str = ".json";
const SERVICE_ACCOUNT_TYPE: &str = "service_account";

struct ServiceAccountKey {
    private_pem: String,
    public_pem: String,
}

impl Session {
    pub(crate) async fn handle_service_account(
        &mut self,
        id: Option<&Value>,
        name: Option<&Value>,
        client_email: Option<&Value>,
    ) -> Option<String> {
        let name = read_string(name);
        let client_email = read_string(client_email);
        let (Some(name), Some(client_email)) = (name, client_email) else {
            return Some(plain_error(id, INVALID_LINE_MESSAGE));
        };
        if !is_service_account_file_name(name) {
            return Some(plain_error(id, INVALID_LINE_MESSAGE));
        }
        let key = match generate_service_account_key() {
            Ok(key) => key,
            Err(error) => return Some(error_line(id, &error)),
        };
        let file = match credentials_file(client_email, &key.private_pem) {
            Ok(file) => file,
            Err(error) => return Some(error_line(id, &error)),
        };
        if let Err(error) = std::fs::write(self.data_root().join(name), file) {
            return Some(error_line(
                id,
                &library_failure("Error", &error.to_string()),
            ));
        }
        match self.fake.register_jwt_public_key(&key.public_pem).await {
            Ok(()) => None,
            Err(error) => Some(error_line(id, &error)),
        }
    }
}

fn is_service_account_file_name(name: &str) -> bool {
    name.ends_with(CREDENTIALS_FILE_SUFFIX) && !name.contains('/') && !name.contains('\\')
}

fn generate_service_account_key() -> Result<ServiceAccountKey, CoreError> {
    let pair = aws_lc_rs::rsa::KeyPair::generate(aws_lc_rs::rsa::KeySize::Rsa2048)
        .map_err(|_| library_failure("Error", "RSA key generation failed"))?;
    let private_der = pair
        .as_der()
        .map_err(|_| library_failure("Error", "RSA private key export failed"))?;
    let public_der = pair
        .public_key()
        .as_der()
        .map_err(|_| library_failure("Error", "RSA public key export failed"))?;
    Ok(ServiceAccountKey {
        private_pem: pem_armour("PRIVATE KEY", private_der.as_ref())?,
        public_pem: pem_armour("PUBLIC KEY", public_der.as_ref())?,
    })
}

fn pem_armour(label: &str, der: &[u8]) -> Result<String, CoreError> {
    let encoded = base64::engine::general_purpose::STANDARD.encode(der);
    let mut pem = format!("-----BEGIN {label}-----\n").into_bytes();
    for chunk in encoded.as_bytes().chunks(64) {
        pem.extend_from_slice(chunk);
        pem.push(b'\n');
    }
    pem.extend_from_slice(format!("-----END {label}-----\n").as_bytes());
    String::from_utf8(pem).map_err(|_| library_failure("Error", "RSA key export failed"))
}

fn credentials_file(client_email: &str, private_pem: &str) -> Result<String, CoreError> {
    let mut file = Map::new();
    file.insert(
        "type".to_owned(),
        Value::String(SERVICE_ACCOUNT_TYPE.to_owned()),
    );
    file.insert(
        "client_email".to_owned(),
        Value::String(client_email.to_owned()),
    );
    file.insert(
        "private_key".to_owned(),
        Value::String(private_pem.to_owned()),
    );
    serde_json::to_string(&Value::Object(file))
        .map_err(|error| library_failure("Error", &error.to_string()))
}
