use std::fs;
use std::io::ErrorKind;

use serde_json::Value;

use crate::error::CoreError;
use crate::types::settings::{CredentialProfile, PickFileResponse, PickFileValidation};

pub(crate) const MAX_CREDENTIALS_FILE_BYTES: u64 = 1_000_000;
const ERROR_PERMISSION_DENIED: &str = "permission-denied";
const ERROR_NOT_A_FILE: &str = "not-a-file";
const ERROR_UNREADABLE: &str = "unreadable";
const ERROR_TOO_LARGE: &str = "too-large";
const EPERM: i32 = 1;
const REQUIRED_KEYS: [&str; 3] = ["client_email", "private_key", "project_id"];

/// Post-dialog half of `settings:pick-file`; the UI runs the native open
/// dialog itself and passes the chosen path, or `None` for a cancel.
///
/// # Errors
///
/// Never errors: every file problem (size cap, read failure, invalid JSON,
/// missing keys) comes back in-band on `validation`, matching the shipped
/// handler.
#[allow(clippy::unnecessary_wraps)]
pub fn pick_credentials_file(
    file_path: Option<String>,
    validate: Option<CredentialProfile>,
) -> Result<PickFileResponse, CoreError> {
    let Some(path) = file_path else {
        return Ok(PickFileResponse {
            file_path: None,
            validation: None,
        });
    };
    if validate != Some(CredentialProfile::GoogleServiceAccount) {
        return Ok(PickFileResponse {
            file_path: Some(path),
            validation: None,
        });
    }
    Ok(picked_validated(path))
}

fn picked_validated(path: String) -> PickFileResponse {
    let meta = match fs::metadata(&path) {
        Ok(meta) => meta,
        Err(err) => return validation_error(&path, &err),
    };
    if meta.len() > MAX_CREDENTIALS_FILE_BYTES {
        return PickFileResponse {
            file_path: Some(path),
            validation: Some(PickFileValidation {
                ok: false,
                error: Some(ERROR_TOO_LARGE.to_owned()),
            }),
        };
    }
    match fs::read(&path) {
        Err(err) => validation_error(&path, &err),
        Ok(bytes) => PickFileResponse {
            file_path: Some(path),
            validation: Some(validate_google_service_account_json(
                &String::from_utf8_lossy(&bytes),
            )),
        },
    }
}

fn validation_error(path: &str, err: &std::io::Error) -> PickFileResponse {
    PickFileResponse {
        file_path: Some(path.to_owned()),
        validation: Some(PickFileValidation {
            ok: false,
            error: Some(pick_file_error_code(err).to_owned()),
        }),
    }
}

fn pick_file_error_code(err: &std::io::Error) -> &'static str {
    match err.kind() {
        ErrorKind::NotFound => ERROR_UNREADABLE,
        ErrorKind::PermissionDenied => ERROR_PERMISSION_DENIED,
        ErrorKind::IsADirectory => ERROR_NOT_A_FILE,
        _ if err.raw_os_error() == Some(EPERM) => ERROR_PERMISSION_DENIED,
        _ => ERROR_UNREADABLE,
    }
}

fn validate_google_service_account_json(raw_contents: &str) -> PickFileValidation {
    let Ok(parsed) = serde_json::from_str::<Value>(raw_contents) else {
        return verdict_error("File is not valid JSON.");
    };
    let Value::Object(record) = parsed else {
        return verdict_error("JSON root must be an object.");
    };
    let missing: Vec<&str> = REQUIRED_KEYS
        .iter()
        .copied()
        .filter(|key| {
            !matches!(
                record.get(*key),
                Some(Value::String(text)) if !text.is_empty()
            )
        })
        .collect();
    if missing.is_empty() {
        return PickFileValidation {
            ok: true,
            error: None,
        };
    }
    let plural = if missing.len() > 1 { "s" } else { "" };
    verdict_error(&format!(
        "Missing required key{plural}: {}.",
        missing.join(", ")
    ))
}

fn verdict_error(error: &str) -> PickFileValidation {
    PickFileValidation {
        ok: false,
        error: Some(error.to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::{pick_credentials_file, validate_google_service_account_json};
    use crate::types::settings::CredentialProfile;
    use std::io::Write;

    fn verdict_json(raw: &str) -> String {
        serde_json::to_string(&validate_google_service_account_json(raw)).expect("serializable")
    }

    fn fail_json(error: &str) -> String {
        format!("{{\"ok\":false,\"error\":\"{error}\"}}")
    }

    #[test]
    fn cancel_has_no_validation_key() {
        let response = pick_credentials_file(None, Some(CredentialProfile::GoogleServiceAccount))
            .expect("in-band");
        assert_eq!(response.file_path, None);
        assert!(response.validation.is_none());
        assert_eq!(
            serde_json::to_string(&response).expect("serializable"),
            "{\"filePath\":null}"
        );
    }

    #[test]
    fn unvalidated_pick_never_reads() {
        let response = pick_credentials_file(Some("/definitely/does/not/exist".to_owned()), None)
            .expect("in-band");
        assert_eq!(
            serde_json::to_string(&response).expect("serializable"),
            "{\"filePath\":\"/definitely/does/not/exist\"}"
        );
    }

    #[test]
    fn service_account_verdicts() {
        assert_eq!(
            verdict_json("{\"client_email\":\"a@b.c\",\"private_key\":\"p\",\"project_id\":\"i\"}"),
            "{\"ok\":true}"
        );
        assert_eq!(
            verdict_json("{ not valid json"),
            fail_json("File is not valid JSON.")
        );
        assert_eq!(
            verdict_json("[1,2]"),
            fail_json("JSON root must be an object.")
        );
        assert_eq!(
            verdict_json("null"),
            fail_json("JSON root must be an object.")
        );
        assert_eq!(
            verdict_json("{\"client_email\":\"a@b.c\"}"),
            fail_json("Missing required keys: private_key, project_id.")
        );
        assert_eq!(
            verdict_json("{\"client_email\":\"a@b.c\",\"private_key\":\"\",\"project_id\":5}"),
            fail_json("Missing required keys: private_key, project_id.")
        );
        assert_eq!(
            verdict_json("{}"),
            fail_json("Missing required keys: client_email, private_key, project_id.")
        );
    }

    #[test]
    fn missing_single_key_uses_singular_word() {
        assert_eq!(
            verdict_json("{\"client_email\":\"a@b.c\",\"private_key\":\"p\",\"project_id\":null}"),
            fail_json("Missing required key: project_id.")
        );
    }

    #[test]
    fn validated_pick_reports_too_large_at_the_cap_boundary() {
        let dir = tempfile::tempdir().expect("tempdir");
        let big = dir.path().join("big.json");
        let mut file = std::fs::File::create(&big).expect("create");
        file.write_all(&vec![b' '; 1_000_001]).expect("write");
        let response = pick_credentials_file(
            Some(big.to_string_lossy().into_owned()),
            Some(CredentialProfile::GoogleServiceAccount),
        )
        .expect("in-band");
        assert_eq!(
            response.validation.expect("validation").error.as_deref(),
            Some("too-large")
        );

        let exact = dir.path().join("exact.json");
        let mut file = std::fs::File::create(&exact).expect("create");
        let body = b"{\"client_email\":\"a@b.c\",\"private_key\":\"p\",\"project_id\":\"";
        file.write_all(body).expect("write");
        let filler = vec![b'x'; 1_000_000 - body.len() - 2];
        file.write_all(&filler).expect("write");
        file.write_all(b"\"}").expect("write");
        assert_eq!(std::fs::metadata(&exact).expect("meta").len(), 1_000_000);
        let response = pick_credentials_file(
            Some(exact.to_string_lossy().into_owned()),
            Some(CredentialProfile::GoogleServiceAccount),
        )
        .expect("in-band");
        assert!(response.validation.expect("validation").ok);
    }

    #[test]
    fn validated_pick_on_a_directory_reports_not_a_file() {
        let dir = tempfile::tempdir().expect("tempdir");
        let response = pick_credentials_file(
            Some(dir.path().to_string_lossy().into_owned()),
            Some(CredentialProfile::GoogleServiceAccount),
        )
        .expect("in-band");
        let validation = response.validation.expect("validation");
        assert!(!validation.ok);
        assert_eq!(validation.error.as_deref(), Some("not-a-file"));
    }

    #[test]
    fn validated_pick_on_missing_file_reports_unreadable() {
        let dir = tempfile::tempdir().expect("tempdir");
        let missing = dir.path().join("gone.json");
        let response = pick_credentials_file(
            Some(missing.to_string_lossy().into_owned()),
            Some(CredentialProfile::GoogleServiceAccount),
        )
        .expect("in-band");
        assert_eq!(
            response.validation.expect("validation").error.as_deref(),
            Some("unreadable")
        );
    }
}
