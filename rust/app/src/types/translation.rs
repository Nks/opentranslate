use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::types::js_number::JsNumber;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TranslationInput {
    #[serde(
        default,
        deserialize_with = "crate::types::deserialize_present_value",
        skip_serializing_if = "Option::is_none"
    )]
    pub text: Option<Value>,
    #[serde(
        default,
        deserialize_with = "crate::types::deserialize_present_value",
        skip_serializing_if = "Option::is_none"
    )]
    pub source: Option<Value>,
    #[serde(
        default,
        deserialize_with = "crate::types::deserialize_present_value",
        skip_serializing_if = "Option::is_none"
    )]
    pub target_language: Option<Value>,
    #[serde(
        default,
        deserialize_with = "crate::types::deserialize_present_value",
        skip_serializing_if = "Option::is_none"
    )]
    pub format: Option<Value>,
    #[serde(
        default,
        deserialize_with = "crate::types::deserialize_present_value",
        skip_serializing_if = "Option::is_none"
    )]
    pub timeout_ms: Option<Value>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TranslationOutput {
    pub translated_text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detected_source_language: Option<String>,
    pub provider: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw_metadata: Option<Value>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct LanguageDetectionResult {
    pub detected_language: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confidence: Option<JsNumber>,
}

#[cfg_attr(feature = "ffi", derive(uniffi::Enum))]
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "mode", rename_all = "lowercase")]
pub enum SourceLanguageSelection {
    #[serde(rename = "auto")]
    Auto,
    #[serde(rename = "explicit")]
    Explicit { code: String },
}

#[cfg(test)]
mod tests {
    use super::{
        LanguageDetectionResult, SourceLanguageSelection, TranslationInput, TranslationOutput,
    };
    use crate::types::js_number::JsNumber;
    use crate::types::test_support::assert_round_trips;
    use serde_json::Value;

    #[test]
    fn translation_input_auto_omits_optional_keys_contract_503() {
        let parsed: TranslationInput =
            serde_json::from_str(r#"{"text":"Hi","source":{"mode":"auto"},"targetLanguage":"es"}"#)
                .unwrap();
        assert_eq!(
            serde_json::to_string(&parsed).unwrap(),
            r#"{"text":"Hi","source":{"mode":"auto"},"targetLanguage":"es"}"#
        );
    }

    #[test]
    fn translation_input_explicit_carries_format_and_timeout_ipc_translation_179() {
        let json = r#"{"text":"Hello","source":{"mode":"explicit","code":"en"},"targetLanguage":"es","format":"text","timeoutMs":250}"#;
        assert_round_trips::<TranslationInput>(json);
        let parsed: TranslationInput = serde_json::from_str(json).unwrap();
        assert_eq!(
            parsed.source,
            Some(serde_json::json!({ "mode": "explicit", "code": "en" }))
        );
        assert_eq!(parsed.format, Some(Value::String("text".into())));
        assert_eq!(parsed.timeout_ms, Some(serde_json::json!(250)));
    }

    #[test]
    fn translation_input_accepts_unvalidated_loose_fields_ipc_translation_183_187() {
        let loose_json = r#"{"text":"Hi","source":{"mode":"auto"},"targetLanguage":"es","format":42,"timeoutMs":null}"#;
        let loose: TranslationInput = serde_json::from_str(loose_json).unwrap();
        assert_eq!(loose.format, Some(serde_json::json!(42)));
        assert_eq!(loose.timeout_ms, Some(Value::Null));
        assert_round_trips::<TranslationInput>(loose_json);
    }

    #[test]
    fn translation_input_accepts_unvalidated_text_source_target_ipc_translation_183() {
        for loose in [
            r#"{"text":42,"source":{"mode":"auto"},"targetLanguage":{"a":1}}"#,
            r#"{"text":null,"source":{"mode":"explicit","code":7},"targetLanguage":true}"#,
            r#"{"source":{"mode":"auto"},"targetLanguage":"es"}"#,
            r#"{"text":"Hi","targetLanguage":"es"}"#,
            r#"{"text":"Hi","source":{"mode":"auto"}}"#,
            "{}",
        ] {
            assert_round_trips::<TranslationInput>(loose);
        }
        let parsed: TranslationInput =
            serde_json::from_str(r#"{"text":42,"source":true,"targetLanguage":[1]}"#).unwrap();
        assert_eq!(
            serde_json::to_value(&parsed).unwrap(),
            serde_json::json!({ "text": 42, "source": true, "targetLanguage": [1] })
        );
    }

    #[test]
    fn translation_output_omits_unset_fields_ipc_translation_203() {
        let parsed: TranslationOutput =
            serde_json::from_str(r#"{"translatedText":"Hola","provider":"google"}"#).unwrap();
        assert_eq!(
            serde_json::to_string(&parsed).unwrap(),
            r#"{"translatedText":"Hola","provider":"google"}"#
        );
    }

    #[test]
    fn translation_output_with_detected_source_ipc_translation_206() {
        let json = r#"{"translatedText":"Hola","detectedSourceLanguage":"es","provider":"google"}"#;
        let parsed: TranslationOutput = serde_json::from_str(json).unwrap();
        assert_eq!(serde_json::to_string(&parsed).unwrap(), json);
    }

    #[test]
    fn detection_result_optional_confidence_ipc_translation_288() {
        let with_confidence: LanguageDetectionResult =
            serde_json::from_str(r#"{"detectedLanguage":"es","confidence":0.95}"#).unwrap();
        assert_eq!(
            serde_json::to_string(&with_confidence).unwrap(),
            r#"{"detectedLanguage":"es","confidence":0.95}"#
        );
        let without_confidence: LanguageDetectionResult =
            serde_json::from_str(r#"{"detectedLanguage":"es"}"#).unwrap();
        assert_eq!(
            serde_json::to_string(&without_confidence).unwrap(),
            r#"{"detectedLanguage":"es"}"#
        );
    }

    #[test]
    fn detection_result_integral_confidence_ipc_translation_288() {
        assert_round_trips::<LanguageDetectionResult>(
            r#"{"detectedLanguage":"es","confidence":1}"#,
        );
        let parsed: LanguageDetectionResult =
            serde_json::from_str(r#"{"detectedLanguage":"es","confidence":1}"#).unwrap();
        assert_eq!(parsed.confidence, Some(JsNumber::new(1.0)));
        assert_eq!(
            serde_json::to_string(&parsed).unwrap(),
            r#"{"detectedLanguage":"es","confidence":1}"#
        );
    }

    #[test]
    fn source_selection_spellings_ipc_translation_179() {
        assert_eq!(
            serde_json::to_string(&SourceLanguageSelection::Auto).unwrap(),
            r#"{"mode":"auto"}"#
        );
        assert_eq!(
            serde_json::to_value(SourceLanguageSelection::Explicit { code: "xx".into() }).unwrap(),
            serde_json::json!({ "mode": "explicit", "code": "xx" })
        );
        assert_eq!(
            serde_json::from_str::<SourceLanguageSelection>(r#"{"mode":"explicit","code":"en"}"#)
                .unwrap(),
            SourceLanguageSelection::Explicit { code: "en".into() }
        );
    }
}
