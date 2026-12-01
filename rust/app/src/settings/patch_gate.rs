use serde_json::Value;

use crate::error::{CoreError, ErrorParts};
use crate::settings::zod::invalid_type;
use crate::types::settings::SettingsPatch;

pub(crate) fn check_patch_shape(patch: &SettingsPatch) -> Result<(), CoreError> {
    let candidates = [
        ("app", patch.app.as_ref()),
        ("providers", patch.providers.as_ref()),
    ];
    for (name, value) in candidates {
        if let Some(value) = value
            && !value.is_object()
        {
            return Err(patch_shape_error(name, value));
        }
    }
    Ok(())
}

fn patch_shape_error(name: &str, value: &Value) -> CoreError {
    let tail = invalid_type("object", value);
    let app_text = format!("Invalid settings update at {name}: ");
    let message = format!("{app_text}{tail}");
    CoreError::Unknown(ErrorParts::with_detail("Error", &message, &app_text, &tail))
}

#[cfg(test)]
mod tests {
    use super::check_patch_shape;
    use crate::error::{CoreError, ErrorParts};
    use crate::types::settings::SettingsPatch;

    fn patch(text: &str) -> SettingsPatch {
        serde_json::from_str(text).expect("patch")
    }

    fn reject(text: &str) -> ErrorParts {
        match check_patch_shape(&patch(text)) {
            Err(CoreError::Unknown(parts)) => parts,
            Err(other) => panic!("expected unknown category, got {other:?}"),
            Ok(()) => panic!("expected rejection for {text}"),
        }
    }

    #[test]
    fn object_and_absent_patch_keys_pass_the_gate() {
        for text in [
            "{}",
            r#"{"app": {"theme": "dark"}}"#,
            r#"{"providers": {"google": {"enabled": true}}}"#,
            r#"{"app": {}, "providers": {}}"#,
        ] {
            assert!(check_patch_shape(&patch(text)).is_ok(), "case: {text}");
        }
    }

    #[test]
    fn non_object_patch_values_report_the_offending_key_first() {
        let parts = reject(r#"{"app": "xy", "providers": 5}"#);
        assert_eq!(parts.app_text, "Invalid settings update at app: ");
        assert_eq!(
            parts.detail.as_deref(),
            Some("Invalid input: expected object, received string")
        );
        assert_eq!(
            parts.message,
            "Invalid settings update at app: Invalid input: expected object, received string"
        );
        let parts = reject(r#"{"providers": [1]}"#);
        assert_eq!(parts.app_text, "Invalid settings update at providers: ");
        assert_eq!(
            parts.detail.as_deref(),
            Some("Invalid input: expected object, received array")
        );
    }

    #[test]
    fn null_providers_patch_is_present_and_rejected() {
        let parts = reject(r#"{"providers": null}"#);
        assert_eq!(parts.app_text, "Invalid settings update at providers: ");
        assert_eq!(
            parts.detail.as_deref(),
            Some("Invalid input: expected object, received null")
        );
    }

    #[test]
    fn null_app_patch_is_present_and_rejected() {
        let parts = reject(r#"{"app": null}"#);
        assert_eq!(parts.app_text, "Invalid settings update at app: ");
        assert_eq!(
            parts.detail.as_deref(),
            Some("Invalid input: expected object, received null")
        );
    }
}
