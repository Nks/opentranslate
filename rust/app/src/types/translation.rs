use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TranslationInput {
    pub text: String,
    pub source: SourceLanguageSelection,
    pub target_language: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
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
    pub confidence: Option<f64>,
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
    use crate::types::test_support::assert_round_trips;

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
    fn translation_input_explicit_carries_format_ipc_translation_179() {
        let json = r#"{"text":"Hello","source":{"mode":"explicit","code":"en"},"targetLanguage":"es","format":"html"}"#;
        assert_round_trips::<TranslationInput>(json);
        let parsed: TranslationInput = serde_json::from_str(json).unwrap();
        assert_eq!(
            parsed.source,
            SourceLanguageSelection::Explicit {
                code: "en".to_owned()
            }
        );
        assert_eq!(parsed.format, Some("html".to_owned()));
    }

    #[test]
    fn translation_input_maps_null_and_absent_format_to_none_ipc_translation_183() {
        for case in [
            r#"{"text":"Hi","source":{"mode":"auto"},"targetLanguage":"es","format":null}"#,
            r#"{"text":"Hi","source":{"mode":"auto"},"targetLanguage":"es"}"#,
        ] {
            let parsed: TranslationInput = serde_json::from_str(case).unwrap();
            assert!(parsed.format.is_none(), "case: {case}");
            assert!(
                !serde_json::to_string(&parsed).unwrap().contains("format"),
                "case: {case}"
            );
        }
    }

    #[test]
    fn translation_input_rejects_payloads_that_are_not_their_types_ipc_translation_183() {
        for case in [
            r#"{"text":42,"source":{"mode":"auto"},"targetLanguage":"es"}"#,
            r#"{"text":null,"source":{"mode":"auto"},"targetLanguage":"es"}"#,
            r#"{"text":"Hi","source":{"mode":"auto"},"targetLanguage":{"a":1}}"#,
            r#"{"text":"Hi","source":{"mode":"explicit","code":7},"targetLanguage":"es"}"#,
            r#"{"text":"Hi","source":{"mode":"auto"},"targetLanguage":"es","format":42}"#,
            r#"{"source":{"mode":"auto"},"targetLanguage":"es"}"#,
            r#"{"text":"Hi","targetLanguage":"es"}"#,
        ] {
            let error = serde_json::from_str::<TranslationInput>(case).unwrap_err();
            assert!(!error.to_string().is_empty(), "case: {case}");
        }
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
        let parsed: LanguageDetectionResult =
            serde_json::from_str(r#"{"detectedLanguage":"es","confidence":1}"#).unwrap();
        assert_eq!(parsed.confidence, Some(1.0));
        assert_eq!(
            serde_json::to_string(&parsed).unwrap(),
            r#"{"detectedLanguage":"es","confidence":1.0}"#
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
